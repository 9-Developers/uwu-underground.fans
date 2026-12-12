//! Program entry point.

use std::sync::Arc;

use axum::serve;
use nine_dev_site_lib::{
    server::{self, Server},
    startup,
    telemetry::Telemetry,
};
use tokio::net::TcpListener;
use tracing::info;

mod route;
mod static_assets;
mod wiki;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    startup::load_local_dotenv()?;
    if std::env::args().len() > 1 {
        return Err("usage: uwu_underground_fans".into());
    }
    let telemetry = Telemetry::init(
        "uwu-underground.fans",
        env!("CARGO_PKG_VERSION"),
        &[env!("CARGO_CRATE_NAME")],
    )?;
    server::run(telemetry, run)
}

async fn run(server: Server) -> Result<(), Box<dyn std::error::Error>> {
    let wiki = Arc::new(wiki::Wiki::embedded()?);
    info!(pages = wiki.page_count(), "loaded wiki content");
    let routes = server
        .requests
        .instrument(route::router(wiki), &static_assets::CATALOG);
    let listener = TcpListener::bind(server.address).await?;
    info!(address = %listener.local_addr()?, "listening");

    serve(listener, routes)
        .with_graceful_shutdown(server.shutdown)
        .await?;
    Ok(())
}
