//! Routing and shared page rendering.

use std::sync::Arc;

use askama::Template;
use axum::{
    Router,
    middleware::map_response,
    response::{Html, Redirect},
    routing::get,
};
use nine_dev_site_lib::{browser::security_headers, serving};
use tracing::error;

use crate::{
    static_assets,
    wiki::{CategorySummary, Wiki, title},
};

pub use error::PageError;

mod error;
mod licenses;
mod wiki;

/// Shared request state.
#[derive(Clone)]
pub struct AppState {
    pub wiki: Arc<Wiki>,
}

/// Data used by the base layout on every page.
pub struct Layout {
    /// Categories listed in the sidebar.
    pub categories: Vec<CategorySummary>,
    /// Current search text, echoed in the header search box.
    pub query: String,
}

impl Layout {
    #[must_use]
    pub fn new(wiki: &Wiki, query: impl Into<String>) -> Self {
        Self {
            categories: wiki.categories(),
            query: query.into(),
        }
    }
}

/// Builds the application router.
pub fn router(wiki: Arc<Wiki>) -> Router {
    Router::new()
        .route("/", get(main_page))
        .route("/wiki", get(main_page))
        .route("/wiki/", get(main_page))
        .route("/wiki/{title}", get(wiki::show))
        .route("/licenses", get(licenses::licenses))
        .route("/health", get(health))
        .fallback(error::not_found)
        .with_state(AppState { wiki })
        .merge(asset_routes())
        .layer(map_response(security_headers))
}

fn asset_routes() -> Router {
    serving::asset_router(&static_assets::CATALOG, static_assets::bytes)
}

async fn main_page() -> Redirect {
    Redirect::temporary(&title::href(title::MAIN_PAGE))
}

async fn health() -> &'static str {
    "ok"
}

/// Renders a template, logging failures as a generic server error.
fn render(template: &impl Template, name: &str) -> Result<Html<String>, PageError> {
    template.render().map(Html).map_err(|err| {
        error!(error = %err, template = name, "template render failed");
        PageError::internal_server_error()
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
        response::Response,
    };
    use nine_dev_site_lib::serving;
    use tower::ServiceExt;

    use crate::{static_assets, wiki::Wiki};

    pub async fn get(path: &str) -> Result<Response, Box<dyn std::error::Error>> {
        let app = super::router(Arc::new(Wiki::embedded()?));
        Ok(app.oneshot(Request::get(path).body(Body::empty())?).await?)
    }

    pub async fn get_html(path: &str) -> Result<(StatusCode, String), Box<dyn std::error::Error>> {
        let response = get(path).await?;
        let status = response.status();
        let body = to_bytes(response.into_body(), 4 * 1024 * 1024).await?;
        Ok((status, String::from_utf8(body.to_vec())?))
    }

    #[tokio::test]
    async fn root_redirects_to_main_page() -> Result<(), Box<dyn std::error::Error>> {
        for path in ["/", "/wiki", "/wiki/"] {
            let response = get(path).await?;
            assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
            assert_eq!(response.headers()[header::LOCATION], "/wiki/Main_Page");
        }
        Ok(())
    }

    #[tokio::test]
    async fn health_and_security_headers() -> Result<(), Box<dyn std::error::Error>> {
        let response = get("/health").await?;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        Ok(())
    }

    #[tokio::test]
    async fn pages_reference_served_shared_and_site_assets()
    -> Result<(), Box<dyn std::error::Error>> {
        use nine_dev_site_lib::{assets, switcher};

        let (status, page) = get_html("/wiki/Main_Page").await?;
        assert_eq!(status, StatusCode::OK);
        let script = page.find(switcher::JS.url).ok_or("missing theme script")?;
        assert!(script < page.find(r#"rel="stylesheet""#).ok_or("missing CSS")?);
        for url in [
            assets::theme::PALETTE.url,
            switcher::JS.url,
            switcher::CSS.url,
            static_assets::static_url("main.css"),
            static_assets::static_url("images/logo.svg"),
        ] {
            assert!(page.contains(url), "{url}");
            let response = get(url).await?;
            assert_eq!(response.status(), StatusCode::OK, "{url}");
            assert_eq!(
                response.headers()[header::CACHE_CONTROL],
                serving::IMMUTABLE
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn unknown_paths_render_not_found_pages() -> Result<(), Box<dyn std::error::Error>> {
        for path in [
            "/nope",
            "/wiki/No_Such_Page",
            "/wiki/Help:Editing",
            "/static/x.css",
        ] {
            let (status, page) = get_html(path).await?;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            if !path.starts_with("/static/") {
                assert!(page.contains("Page not found"), "{path}");
            }
        }
        Ok(())
    }

    #[test]
    fn compiled_css_includes_template_utilities() {
        let css = include_str!("../../public/main.css");
        assert!(css.contains("--ctp-base"));
        assert!(css.contains(".infobox"));
    }
}
