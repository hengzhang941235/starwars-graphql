//! 入口:tokio 运行时 + axum 路由装配。
//!
//! 对应 FastFusion:fusion-lite/src/webserver.rs 里同样是 axum Router 挂 GraphQL 服务,
//! `enable_graphiql=true` 时同样在浏览器里给你一个 GraphiQL。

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

/// GET / —— 内嵌的 GraphiQL 交互界面,请求发往 /graphql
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

    // 数据在启动时一次性加载进内存(Phase 2:换成 parquet)
    let store = Store::load("data").context("加载种子数据失败(请在项目根目录运行 cargo run)")?;
    let schema = build_schema(store);

    let app = Router::new()
        .route("/", get(graphiql))
        // GraphQL 是一个 tower Service,直接挂到路由上(POST 查询;也支持 GET)
        .route_service("/graphql", GraphQL::new(schema));

    let addr = "127.0.0.1:8000";
    tracing::info!("GraphiQL: http://{addr}");
    axum::serve(TcpListener::bind(addr).await?, app)
        .await
        .context("HTTP 服务退出")?;
    Ok(())
}
