//! Markdown rendering with wiki links, section anchors, and safe output.

use std::collections::HashMap;

use pulldown_cmark::{CowStr, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd, html};

use super::title;

/// One entry in a page's table of contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub id: String,
    pub text: String,
}

/// HTML and metadata produced from a page body.
#[derive(Debug)]
pub struct Rendered {
    pub html: String,
    pub toc: Vec<TocEntry>,
    /// Plain text used for search.
    pub text: String,
}

/// Renders trusted-but-reviewed Markdown.
///
/// Raw HTML is shown as text, links must use a safe scheme, and images must
/// refer to files under `public/`. `[[Target]]` and `[[Target|label]]` link
/// to wiki pages; `exists` decides whether a target is rendered as a missing
/// ("red") link. `image_url` maps a `public/` path to its served URL.
///
/// # Errors
/// Returns a message for invalid wiki link targets, unsafe link schemes, and
/// unknown or external images.
pub fn render(
    source: &str,
    exists: impl Fn(&str) -> bool,
    image_url: impl Fn(&str) -> Option<&'static str>,
) -> Result<Rendered, String> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS;
    let mut events = Vec::new();
    let mut text = String::new();
    let mut in_missing_link = false;

    for event in Parser::new_ext(source, options) {
        match event {
            Event::Html(raw) | Event::InlineHtml(raw) => events.push(Event::Text(raw)),
            Event::Start(Tag::Link {
                link_type: LinkType::WikiLink { .. },
                dest_url,
                title: link_title,
                id,
            }) => {
                let (page, fragment) = dest_url
                    .split_once('#')
                    .map_or((&*dest_url, None), |(page, fragment)| {
                        (page, Some(fragment))
                    });
                let slug = title::normalize(page)
                    .ok_or_else(|| format!("invalid wiki link target `{dest_url}`"))?;
                let mut href = title::href(&slug);
                if let Some(fragment) = fragment {
                    href = format!("{href}#{}", title::anchor(fragment));
                }
                if exists(&slug) {
                    events.push(Event::Start(Tag::Link {
                        link_type: LinkType::Inline,
                        dest_url: href.into(),
                        title: link_title,
                        id,
                    }));
                } else {
                    in_missing_link = true;
                    let mut tooltip = String::new();
                    html::push_html(
                        &mut tooltip,
                        std::iter::once(Event::Text(
                            format!("{} (page does not exist)", title::display(&slug)).into(),
                        )),
                    );
                    events.push(Event::InlineHtml(
                        format!(r#"<a class="new" href="{href}" title="{tooltip}">"#).into(),
                    ));
                }
            }
            Event::End(TagEnd::Link) if in_missing_link => {
                in_missing_link = false;
                events.push(Event::InlineHtml("</a>".into()));
            }
            Event::Start(Tag::Link { ref dest_url, .. }) => {
                if !is_safe_link(dest_url) {
                    return Err(format!("unsupported link `{dest_url}`"));
                }
                events.push(event);
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title: image_title,
                id,
            }) => {
                let url = image_url(&dest_url).ok_or_else(|| {
                    format!("image `{dest_url}` must be a file under public/images/")
                })?;
                events.push(Event::Start(Tag::Image {
                    link_type,
                    dest_url: url.into(),
                    title: image_title,
                    id,
                }));
            }
            Event::Text(ref value) | Event::Code(ref value) => {
                text.push_str(value);
                text.push(' ');
                events.push(event);
            }
            Event::SoftBreak | Event::HardBreak => {
                text.push(' ');
                events.push(event);
            }
            other => events.push(other),
        }
    }

    let toc = assign_heading_ids(&mut events);
    let mut output = String::with_capacity(source.len() * 3 / 2);
    html::push_html(&mut output, events.into_iter());
    Ok(Rendered {
        html: output,
        toc,
        text,
    })
}

fn assign_heading_ids(events: &mut [Event<'_>]) -> Vec<TocEntry> {
    let mut toc = Vec::new();
    let mut used = HashMap::<String, usize>::new();
    let mut index = 0;
    while index < events.len() {
        let Some(Event::Start(Tag::Heading { level, .. })) = events.get(index) else {
            index += 1;
            continue;
        };
        let level = *level;
        let mut heading = String::new();
        let mut end = index + 1;
        while let Some(event) = events.get(end) {
            match event {
                Event::End(TagEnd::Heading(_)) => break,
                Event::Text(value) | Event::Code(value) => heading.push_str(value),
                _ => {}
            }
            end += 1;
        }
        let base = title::anchor(&heading);
        let count = used.entry(base.clone()).or_default();
        *count += 1;
        let id = if *count == 1 {
            base
        } else {
            format!("{base}_{count}")
        };
        if let Some(Event::Start(Tag::Heading { id: slot, .. })) = events.get_mut(index) {
            *slot = Some(CowStr::from(id.clone()));
        }
        let level = match level {
            HeadingLevel::H2 => Some(2),
            HeadingLevel::H3 => Some(3),
            _ => None,
        };
        if let Some(level) = level {
            toc.push(TocEntry {
                level,
                id,
                text: heading.trim().to_owned(),
            });
        }
        index = end + 1;
    }
    toc
}

fn is_safe_link(url: &str) -> bool {
    let scheme_end = url.find(':');
    let path_start = url.find(['/', '?', '#']);
    match scheme_end {
        // No scheme, or the colon belongs to the path, query, or fragment.
        None => !url.starts_with("//"),
        Some(colon) if path_start.is_some_and(|start| start < colon) => !url.starts_with("//"),
        Some(colon) => {
            let scheme = url[..colon].to_ascii_lowercase();
            ["http", "https", "mailto"].contains(&scheme.as_str())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_simple(source: &str) -> Result<Rendered, String> {
        render(
            source,
            |slug| slug == "Existing_Page",
            |path| (path == "images/a.svg").then_some("/static/images/a.0123456789abcdef.svg"),
        )
    }

    #[test]
    fn wiki_links_resolve_and_mark_missing_pages() -> Result<(), String> {
        let page = render_simple(
            "See [[existing page]], [[Existing Page#Early days|its history]], and [[Nope & co]].",
        );
        assert!(page.is_err(), "`&` is not addressable");
        let page = render_simple(
            "See [[Existing Page]], [[Existing Page#Early days|its history]], and [[Missing page]].",
        )?;
        assert!(
            page.html
                .contains(r#"<a href="/wiki/Existing_Page">Existing Page</a>"#)
        );
        assert!(
            page.html
                .contains(r#"<a href="/wiki/Existing_Page#Early_days">its history</a>"#)
        );
        assert!(page.html.contains(
            r#"<a class="new" href="/wiki/Missing_page" title="Missing page (page does not exist)">Missing page</a>"#
        ));
        Ok(())
    }

    #[test]
    fn raw_html_is_escaped() -> Result<(), String> {
        let page = render_simple("<script>alert(1)</script>\n\nHi <b onclick=x>there</b>")?;
        assert!(!page.html.contains("<script"));
        assert!(!page.html.contains("<b "));
        assert!(page.html.contains("&lt;script&gt;"));
        Ok(())
    }

    #[test]
    fn unsafe_links_and_unknown_images_are_rejected() {
        for source in [
            "[x](javascript:alert(1))",
            "[x](JavaScript:alert(1))",
            "[x](data:text/html,hi)",
            "[x](//evil.example)",
            "![x](https://example.com/a.png)",
            "![x](images/missing.png)",
        ] {
            assert!(render_simple(source).is_err(), "{source}");
        }
        for source in [
            "[x](https://example.com)",
            "[x](mailto:someone@example.com)",
            "[x](/wiki/Main_Page)",
            "[x](#Section)",
            "[x](/wiki/Category:Members)",
            "![x](images/a.svg)",
        ] {
            assert!(render_simple(source).is_ok(), "{source}");
        }
    }

    #[test]
    fn headings_get_unique_ids_and_toc_entries() -> Result<(), String> {
        let page = render_simple("## History\n\n### Early `days`\n\n## History\n\n#### Deep")?;
        assert_eq!(
            page.toc,
            vec![
                TocEntry {
                    level: 2,
                    id: "History".into(),
                    text: "History".into()
                },
                TocEntry {
                    level: 3,
                    id: "Early_days".into(),
                    text: "Early days".into()
                },
                TocEntry {
                    level: 2,
                    id: "History_2".into(),
                    text: "History".into()
                },
            ]
        );
        assert!(page.html.contains(r#"<h2 id="History_2">"#));
        assert!(page.html.contains(r#"<h4 id="Deep">"#));
        Ok(())
    }
}
