//! Third-party license notices bundled with the executable.

use askama::Template;
use axum::{extract::State, response::Html};

use super::{AppState, Layout, PageError, render};

#[derive(Template)]
#[template(path = "licenses.html")]
struct LicensesPage {
    title: &'static str,
    layout: Layout,
}

/// Renders bundled third-party notices.
///
/// # Errors
/// Returns `500 Internal Server Error` if template rendering fails.
pub async fn licenses(State(state): State<AppState>) -> Result<Html<String>, PageError> {
    render(
        &LicensesPage {
            title: "Open-source licenses",
            layout: Layout::new(&state.wiki, ""),
        },
        "licenses",
    )
}
