//! Entry point: tokio runtime + axum router assembly.
//!
//! FastFusion counterpart: fusion-lite/src/webserver.rs likewise mounts the
//! GraphQL service on an axum Router, and with `enable_graphiql=true` it also
//! serves you a GraphiQL page in the browser.

mod model;
mod schema;
mod store;

use anyhow::Context as _;
use async_graphql::http::GraphiQLSource;
use async_graphql_axum::GraphQL;
use axum::{
    Router,
    response::{Html, IntoResponse},
    routing::get,
};
use tokio::net::TcpListener;

use crate::schema::build_schema;
use crate::store::Store;

/// GET / — the embedded GraphiQL UI; queries are sent to /graphql
async fn graphiql() -> impl IntoResponse {
    Html(GraphiQLSource::build().endpoint("/graphql").finish())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Data is loaded into memory once at startup (Phase 2: switch to parquet)
    let store = Store::load("data")
        .context("failed to load seed data (run `cargo run` from the project root)")?;
    let schema = build_schema(store);

    let app = Router::new()
        .route("/", get(graphiql))
        // GraphQL is a tower Service, mounted directly on the router
        // (POST queries; GET is supported too)
        .route_service("/graphql", GraphQL::new(schema));

    let addr = "127.0.0.1:8000";
    tracing::info!("GraphiQL: http://{addr}");
    axum::serve(TcpListener::bind(addr).await?, app)
        .await
        .context("HTTP server exited")?;
    Ok(())
}
