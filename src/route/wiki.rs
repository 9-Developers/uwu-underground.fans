//! Articles, category listings, and special pages under `/wiki/`.

use askama::Template;
use axum::{
    extract::{Path, Query, RawQuery, State},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use super::{AppState, Layout, PageError, render};
use crate::wiki::{Page, Wiki, title};

const MAX_QUERY_LEN: usize = 200;

#[derive(Deserialize)]
pub struct WikiQuery {
    query: Option<String>,
}

#[derive(Template)]
#[template(path = "article.html")]
struct ArticlePage<'a> {
    title: &'a str,
    layout: Layout,
    page: &'a Page,
}

/// One entry in a generated list of pages.
struct ListItem {
    href: String,
    title: String,
    detail: String,
}

#[derive(Template)]
#[template(path = "list.html")]
struct ListPage<'a> {
    title: &'a str,
    layout: Layout,
    intro: String,
    items: Vec<ListItem>,
}

#[derive(Template)]
#[template(path = "search.html")]
struct SearchPage<'a> {
    title: &'a str,
    layout: Layout,
    query: &'a str,
    results: Vec<ListItem>,
}

/// Serves `/wiki/{title}`, redirecting non-canonical titles to their slug.
///
/// # Errors
/// Returns `404 Not Found` for unknown pages and `500` if rendering fails.
pub async fn show(
    State(state): State<AppState>,
    Path(requested): Path<String>,
    Query(params): Query<WikiQuery>,
    RawQuery(raw_query): RawQuery,
) -> Result<Response, PageError> {
    let slug = title::normalize(&requested).ok_or_else(PageError::not_found)?;
    if slug != requested {
        let query = raw_query.map_or_else(String::new, |query| format!("?{query}"));
        return Ok(Redirect::permanent(&format!("{}{query}", title::href(&slug))).into_response());
    }
    let wiki = &state.wiki;
    match slug.split_once(':') {
        None => article(wiki, &slug),
        Some((title::CATEGORY, name)) => category(wiki, name),
        Some((title::SPECIAL, "AllPages")) => all_pages(wiki),
        Some((title::SPECIAL, "Categories")) => categories(wiki),
        Some((title::SPECIAL, "Search")) => search(wiki, params.query.as_deref().unwrap_or("")),
        Some(_) => Err(PageError::not_found()),
    }
}

fn article(wiki: &Wiki, slug: &str) -> Result<Response, PageError> {
    let page = wiki.page(slug).ok_or_else(PageError::not_found)?;
    let template = ArticlePage {
        title: &page.title,
        layout: Layout::new(wiki, ""),
        page,
    };
    Ok(render(&template, "article")?.into_response())
}

fn page_item(page: &Page) -> ListItem {
    ListItem {
        href: title::href(&page.slug),
        title: page.title.clone(),
        detail: page.summary.clone(),
    }
}

fn category(wiki: &Wiki, name: &str) -> Result<Response, PageError> {
    let pages = wiki.category(name).ok_or_else(PageError::not_found)?;
    let items: Vec<_> = pages.map(page_item).collect();
    let heading = format!("Category: {}", title::display(name));
    let template = ListPage {
        title: &heading,
        layout: Layout::new(wiki, ""),
        intro: format!(
            "{} {} in this category.",
            items.len(),
            if items.len() == 1 {
                "page is"
            } else {
                "pages are"
            }
        ),
        items,
    };
    Ok(render(&template, "category")?.into_response())
}

fn all_pages(wiki: &Wiki) -> Result<Response, PageError> {
    let template = ListPage {
        title: "All pages",
        layout: Layout::new(wiki, ""),
        intro: format!("This wiki has {} pages.", wiki.page_count()),
        items: wiki.pages().map(page_item).collect(),
    };
    Ok(render(&template, "all pages")?.into_response())
}

fn categories(wiki: &Wiki) -> Result<Response, PageError> {
    let items = wiki
        .categories()
        .into_iter()
        .map(|category| ListItem {
            href: category.href,
            title: category.name,
            detail: format!(
                "{} {}",
                category.count,
                if category.count == 1 { "page" } else { "pages" }
            ),
        })
        .collect();
    let template = ListPage {
        title: "Categories",
        layout: Layout::new(wiki, ""),
        intro: "Every category on this wiki.".into(),
        items,
    };
    Ok(render(&template, "categories")?.into_response())
}

fn search(wiki: &Wiki, query: &str) -> Result<Response, PageError> {
    let query: String = query.trim().chars().take(MAX_QUERY_LEN).collect();
    if let Some(page) = wiki.find(&query) {
        return Ok(Redirect::to(&title::href(&page.slug)).into_response());
    }
    let template = SearchPage {
        title: "Search",
        layout: Layout::new(wiki, query.clone()),
        query: &query,
        results: wiki.search(&query).into_iter().map(page_item).collect(),
    };
    Ok(render(&template, "search")?.into_response())
}

#[cfg(test)]
mod tests {
    use axum::http::{StatusCode, header};

    use crate::route::tests::{get, get_html};

    #[tokio::test]
    async fn article_renders_infobox_toc_and_categories() -> Result<(), Box<dyn std::error::Error>>
    {
        let (status, page) = get_html("/wiki/UwU_Underground").await?;
        assert_eq!(status, StatusCode::OK);
        assert!(page.contains(r#"<aside class="infobox""#));
        assert!(page.contains(r#"<nav class="toc""#));
        assert!(page.contains(r#"href="/wiki/Category:Community""#));
        Ok(())
    }

    #[tokio::test]
    async fn non_canonical_titles_redirect() -> Result<(), Box<dyn std::error::Error>> {
        for (path, location) in [
            ("/wiki/uwu%20underground", "/wiki/Uwu_underground"),
            ("/wiki/main_page", "/wiki/Main_page"),
            (
                "/wiki/special:search?query=uwu",
                "/wiki/Special:Search?query=uwu",
            ),
        ] {
            let response = get(path).await?;
            assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT, "{path}");
            assert_eq!(response.headers()[header::LOCATION], location);
        }
        Ok(())
    }

    #[tokio::test]
    async fn generated_pages_list_content() -> Result<(), Box<dyn std::error::Error>> {
        for (path, expected) in [
            ("/wiki/Special:AllPages", r#"href="/wiki/UwU_Underground""#),
            (
                "/wiki/Special:Categories",
                r#"href="/wiki/Category:Community""#,
            ),
            (
                "/wiki/Category:Community",
                r#"href="/wiki/UwU_Underground""#,
            ),
        ] {
            let (status, page) = get_html(path).await?;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert!(page.contains(expected), "{path}");
        }
        let (status, _) = get_html("/wiki/Category:No_Such_Category").await?;
        assert_eq!(status, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn search_finds_pages_and_jumps_to_exact_titles() -> Result<(), Box<dyn std::error::Error>>
    {
        let response = get("/wiki/Special:Search?query=uwu+underground").await?;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()[header::LOCATION],
            "/wiki/UwU_Underground"
        );

        let (status, page) = get_html("/wiki/Special:Search?query=infobox").await?;
        assert_eq!(status, StatusCode::OK);
        assert!(page.contains(r#"href="/wiki/Wiki_Guide""#));
        assert!(page.contains(r#"value="infobox""#));

        let (status, page) = get_html("/wiki/Special:Search?query=%3Cscript%3E").await?;
        assert_eq!(status, StatusCode::OK);
        assert!(!page.contains("<script>"));
        assert!(page.contains("No pages match"));
        Ok(())
    }
}
