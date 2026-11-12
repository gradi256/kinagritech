pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod routes;
pub mod security;

use config::Config;
use db::DbPool;
use security::extractor::HasConfig;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub pool: DbPool,
    pub config: Arc<Config>,
}

impl HasConfig for AppState {
    fn config(&self) -> &Config {
        &self.config
    }

    fn pool(&self) -> &DbPool {
        &self.pool
    }
}

pub fn create_app(pool: DbPool, config: Config) -> axum::Router {
    let state = AppState {
        pool,
        config: Arc::new(config),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    routes::create_router(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}
