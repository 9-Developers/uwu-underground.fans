//! Page titles, URL slugs, and section anchors.

/// Slug of the page served at `/`.
pub const MAIN_PAGE: &str = "Main_Page";

/// Namespace for generated category listings.
pub const CATEGORY: &str = "Category";

/// Namespace for generated pages such as search.
pub const SPECIAL: &str = "Special";

const MAX_LEN: usize = 200;

/// Converts a title such as `uwu underground` into its canonical slug
/// (`Uwu_underground`). Returns `None` for titles that cannot be addressed.
///
/// Spaces become underscores, runs of underscores collapse, and the first
/// letter of the namespace and the name are capitalized. Only `Category:` and
/// `Special:` namespaces exist.
#[must_use]
pub fn normalize(title: &str) -> Option<String> {
    let joined = title
        .split([' ', '_'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if joined.is_empty()
        || joined.len() > MAX_LEN
        || !joined
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-().,'!:".contains(c))
    {
        return None;
    }
    match joined.split_once(':') {
        None => Some(capitalize(&joined)),
        Some((namespace, name)) => {
            let namespace = capitalize(namespace.trim_end_matches('_'));
            let name = name.trim_start_matches('_');
            if name.is_empty() || name.contains(':') || ![CATEGORY, SPECIAL].contains(&&*namespace)
            {
                return None;
            }
            Some(format!("{namespace}:{}", capitalize(name)))
        }
    }
}

/// Returns the URL path for a canonical slug.
#[must_use]
pub fn href(slug: &str) -> String {
    format!("/wiki/{slug}")
}

/// Returns a human-readable form of a slug's name.
#[must_use]
pub fn display(slug: &str) -> String {
    slug.replace('_', " ")
}

/// Converts heading text into a fragment identifier.
#[must_use]
pub fn anchor(text: &str) -> String {
    let id = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c))
        .collect::<String>();
    if id.is_empty() { "section".into() } else { id }
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_normalize_like_mediawiki() {
        for (input, expected) in [
            ("uwu underground", Some("Uwu_underground")),
            ("  Main   Page ", Some("Main_Page")),
            ("Main__Page", Some("Main_Page")),
            ("category:members", Some("Category:Members")),
            ("Category: Fan art", Some("Category:Fan_art")),
            ("special:Search", Some("Special:Search")),
            ("Help:Editing", None),
            ("Category:", None),
            ("A:B:C", None),
            ("", None),
            ("../etc", None),
            ("a/b", None),
            ("<script>", None),
            ("Caf\u{e9}", None),
        ] {
            assert_eq!(normalize(input).as_deref(), expected, "{input:?}");
        }
        assert_eq!(normalize(&"a".repeat(MAX_LEN + 1)), None);
    }

    #[test]
    fn anchors_are_safe_fragments() {
        assert_eq!(anchor("Early history"), "Early_history");
        assert_eq!(anchor("Q&A <live>"), "QA_live");
        assert_eq!(anchor("???"), "section");
    }
}
