//! Wiki content loaded from Markdown files embedded in the executable.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use include_dir::{Dir, include_dir};
use serde::Deserialize;

pub use markdown::TocEntry;

mod markdown;
pub mod title;

static CONTENT: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/content");

/// Generated pages under the `Special:` namespace.
pub const SPECIAL_PAGES: [&str; 3] = ["Special:AllPages", "Special:Categories", "Special:Search"];

const MAX_SEARCH_RESULTS: usize = 50;

/// All wiki pages and the categories that group them.
#[derive(Debug)]
pub struct Wiki {
    pages: BTreeMap<String, Page>,
    categories: BTreeMap<String, Vec<String>>,
}

/// A rendered article.
#[derive(Debug)]
pub struct Page {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub categories: Vec<CategoryRef>,
    pub infobox: Option<Infobox>,
    pub html: String,
    pub toc: Vec<TocEntry>,
    search_title: String,
    search_text: String,
}

/// A link from a page to one of its categories.
#[derive(Debug, Clone)]
pub struct CategoryRef {
    pub href: String,
    pub name: String,
}

/// A category and the number of pages in it.
#[derive(Debug, Clone)]
pub struct CategorySummary {
    pub href: String,
    pub name: String,
    pub count: usize,
}

/// Structured facts shown beside an article.
#[derive(Debug)]
pub struct Infobox {
    pub title: String,
    pub image: Option<InfoboxImage>,
    pub caption: Option<String>,
    pub rows: Vec<InfoboxRow>,
}

#[derive(Debug)]
pub struct InfoboxImage {
    pub url: &'static str,
    pub alt: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InfoboxRow {
    pub label: String,
    pub value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrontMatter {
    title: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    categories: Vec<String>,
    infobox: Option<InfoboxSource>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InfoboxSource {
    title: Option<String>,
    image: Option<String>,
    image_alt: Option<String>,
    caption: Option<String>,
    #[serde(default)]
    rows: Vec<InfoboxRow>,
}

/// Invalid wiki content, reported with the offending file.
#[derive(Debug)]
pub struct LoadError {
    path: String,
    message: String,
}

impl LoadError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for LoadError {}

struct Source {
    path: String,
    slug: String,
    front: FrontMatter,
    body: String,
    categories: Vec<String>,
}

impl Wiki {
    /// Loads the content compiled into the executable.
    ///
    /// # Errors
    /// Returns the first invalid file, front matter, link, or image found.
    pub fn embedded() -> Result<Self, LoadError> {
        Self::load(&CONTENT, crate::static_assets::lookup)
    }

    /// Loads `wiki/*.md` from a content directory.
    ///
    /// # Errors
    /// Returns the first invalid file, front matter, link, or image found.
    pub fn load(
        content: &Dir<'_>,
        image_url: fn(&str) -> Option<&'static str>,
    ) -> Result<Self, LoadError> {
        let wiki_dir = content
            .get_dir("wiki")
            .ok_or_else(|| LoadError::new("content/wiki", "directory is missing"))?;
        if let Some(dir) = wiki_dir.dirs().next() {
            return Err(LoadError::new(
                dir.path().display().to_string(),
                "nested directories are not supported",
            ));
        }

        let mut sources = Vec::new();
        for file in wiki_dir.files() {
            let path = format!("content/{}", file.path().display());
            if file
                .path()
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'))
            {
                continue;
            }
            sources.push(parse_source(&path, file)?);
        }

        let slugs: BTreeSet<_> = sources.iter().map(|source| source.slug.clone()).collect();
        if !slugs.contains(title::MAIN_PAGE) {
            return Err(LoadError::new(
                format!("content/wiki/{}.md", title::MAIN_PAGE),
                "the main page is missing",
            ));
        }
        let mut categories = BTreeMap::<String, Vec<String>>::new();
        for source in &sources {
            for category in &source.categories {
                categories
                    .entry(category.clone())
                    .or_default()
                    .push(source.slug.clone());
            }
        }
        let exists = |slug: &str| {
            slugs.contains(slug)
                || SPECIAL_PAGES.contains(&slug)
                || slug
                    .strip_prefix("Category:")
                    .is_some_and(|name| categories.contains_key(name))
        };

        let mut pages = BTreeMap::new();
        for source in sources {
            let rendered = markdown::render(&source.body, exists, image_url)
                .map_err(|message| LoadError::new(&source.path, message))?;
            let infobox = source
                .front
                .infobox
                .map(|infobox| build_infobox(&source.path, &source.front.title, infobox, image_url))
                .transpose()?;
            let page = Page {
                search_title: source.front.title.to_lowercase(),
                search_text: format!("{} {}", source.front.summary, rendered.text).to_lowercase(),
                slug: source.slug.clone(),
                title: source.front.title,
                summary: source.front.summary,
                categories: source
                    .categories
                    .iter()
                    .map(|name| CategoryRef {
                        href: title::href(&format!("{}:{name}", title::CATEGORY)),
                        name: title::display(name),
                    })
                    .collect(),
                infobox,
                html: rendered.html,
                toc: rendered.toc,
            };
            pages.insert(source.slug, page);
        }
        Ok(Self { pages, categories })
    }

    /// Returns the article with the given canonical slug.
    #[must_use]
    pub fn page(&self, slug: &str) -> Option<&Page> {
        self.pages.get(slug)
    }

    /// Finds an article by title, ignoring letter case if there is no exact match.
    #[must_use]
    pub fn find(&self, title: &str) -> Option<&Page> {
        let slug = title::normalize(title)?;
        self.pages.get(&slug).or_else(|| {
            self.pages
                .values()
                .find(|page| page.slug.eq_ignore_ascii_case(&slug))
        })
    }

    /// Returns the number of articles.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Returns every article, ordered by slug.
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.pages.values()
    }

    /// Returns the articles in a category, given the category's slug name.
    pub fn category(&self, name: &str) -> Option<impl Iterator<Item = &Page>> {
        self.categories
            .get(name)
            .map(|slugs| slugs.iter().filter_map(|slug| self.pages.get(slug)))
    }

    /// Returns every category with its page count.
    #[must_use]
    pub fn categories(&self) -> Vec<CategorySummary> {
        self.categories
            .iter()
            .map(|(name, slugs)| CategorySummary {
                href: title::href(&format!("{}:{name}", title::CATEGORY)),
                name: title::display(name),
                count: slugs.len(),
            })
            .collect()
    }

    /// Finds articles containing every word of `query`, title matches first
    /// (shortest title first).
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&Page> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let mut title_matches = Vec::new();
        let mut text_matches = Vec::new();
        for page in self.pages.values() {
            if terms.iter().all(|term| page.search_title.contains(term)) {
                title_matches.push(page);
            } else if terms
                .iter()
                .all(|term| page.search_title.contains(term) || page.search_text.contains(term))
            {
                text_matches.push(page);
            }
        }
        // Closer title matches have fewer extra characters.
        title_matches.sort_by_key(|page| page.search_title.len());
        title_matches.extend(text_matches);
        title_matches.truncate(MAX_SEARCH_RESULTS);
        title_matches
    }
}

fn parse_source(path: &str, file: &include_dir::File<'_>) -> Result<Source, LoadError> {
    let file_path = file.path();
    if file_path.extension().is_none_or(|ext| ext != "md") {
        return Err(LoadError::new(path, "wiki pages must be .md files"));
    }
    let stem = file_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| LoadError::new(path, "file name is not valid UTF-8"))?;
    let slug = title::normalize(stem)
        .filter(|slug| slug == stem && !slug.contains(':'))
        .ok_or_else(|| {
            LoadError::new(
                path,
                "file name must be a canonical slug such as `Page_Name.md` (no namespace)",
            )
        })?;
    let text = file
        .contents_utf8()
        .ok_or_else(|| LoadError::new(path, "file is not valid UTF-8"))?
        .replace("\r\n", "\n");
    let rest = text
        .strip_prefix("+++\n")
        .ok_or_else(|| LoadError::new(path, "file must start with `+++` TOML front matter"))?;
    let (front, body) = rest
        .split_once("\n+++\n")
        .or_else(|| rest.strip_suffix("\n+++").map(|front| (front, "")))
        .ok_or_else(|| LoadError::new(path, "front matter is not closed with `+++`"))?;
    let front: FrontMatter =
        toml::from_str(front).map_err(|error| LoadError::new(path, error.to_string()))?;
    if front.title.trim().is_empty() {
        return Err(LoadError::new(path, "title must not be empty"));
    }
    let mut categories = Vec::new();
    for category in &front.categories {
        let name = title::normalize(category)
            .filter(|name| !name.contains(':'))
            .ok_or_else(|| LoadError::new(path, format!("invalid category `{category}`")))?;
        if !categories.contains(&name) {
            categories.push(name);
        }
    }
    Ok(Source {
        path: path.to_owned(),
        slug,
        front,
        body: body.to_owned(),
        categories,
    })
}

fn build_infobox(
    path: &str,
    page_title: &str,
    source: InfoboxSource,
    image_url: fn(&str) -> Option<&'static str>,
) -> Result<Infobox, LoadError> {
    let image = match (source.image, source.image_alt) {
        (None, None) => None,
        (Some(image), Some(alt)) if !alt.trim().is_empty() => Some(InfoboxImage {
            url: image_url(&image).ok_or_else(|| {
                LoadError::new(
                    path,
                    format!("infobox image `{image}` must be a file under public/images/"),
                )
            })?,
            alt,
        }),
        (Some(_), _) => {
            return Err(LoadError::new(path, "infobox image requires image_alt"));
        }
        (None, Some(_)) => {
            return Err(LoadError::new(path, "infobox image_alt requires image"));
        }
    };
    Ok(Infobox {
        title: source.title.unwrap_or_else(|| page_title.to_owned()),
        image,
        caption: source.caption,
        rows: source.rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_content_loads() -> Result<(), LoadError> {
        let wiki = Wiki::embedded()?;
        assert!(wiki.page(title::MAIN_PAGE).is_some());
        Ok(())
    }

    #[test]
    fn embedded_content_has_no_missing_links() -> Result<(), LoadError> {
        let wiki = Wiki::embedded()?;
        for page in wiki.pages() {
            assert!(
                !page.html.contains(r#"class="new""#),
                "{} links to a page that does not exist",
                page.slug
            );
        }
        Ok(())
    }

    #[test]
    fn search_ranks_title_matches_first() -> Result<(), LoadError> {
        let wiki = Wiki::embedded()?;
        let results = wiki.search("UWU underground");
        assert_eq!(
            results.first().map(|page| page.slug.as_str()),
            Some("UwU_Underground")
        );
        assert!(wiki.search("   ").is_empty());
        assert!(wiki.search("zzzz-no-such-term").is_empty());
        Ok(())
    }

    static INVALID_IMAGE: Dir<'static> =
        include_dir!("$CARGO_MANIFEST_DIR/tests/content/bad_image");
    static INVALID_NAME: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/tests/content/bad_name");
    static NO_MAIN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/tests/content/no_main");

    #[test]
    fn invalid_content_is_rejected_with_its_path() {
        for (dir, expected) in [
            (
                &INVALID_IMAGE,
                "Main_Page.md: infobox image requires image_alt",
            ),
            (&INVALID_NAME, "file name must be a canonical slug"),
            (&NO_MAIN, "the main page is missing"),
        ] {
            let error = Wiki::load(dir, crate::static_assets::lookup)
                .err()
                .map_or_else(String::new, |error| error.to_string());
            assert!(error.contains(expected), "{error}");
        }
    }
}
