pub mod config;
pub mod model;
pub mod poller;
pub mod server;
pub mod xml_parser;

use axum::Router;
use axum::routing::get;
use tower_http::cors::CorsLayer;

use crate::poller::AppState;

/// Builds the Axum router with all HTTP & WebSocket routes and CORS enabled.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/data", get(server::get_data))
        .route("/ws", get(server::ws_handler))
        .route("/court/{court_id}", get(server::get_court_page))
        .route("/health", get(server::get_health))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
