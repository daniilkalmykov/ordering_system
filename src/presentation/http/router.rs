use axum::{
    Router, middleware,
    routing::{get, post},
};

use super::{
    cancel_order, complete_order, confirm_order, create_order, create_product, create_stock,
    get_product, get_stock, health, ready, request_logging::log_request,
};

use crate::{AppState, presentation::http::get_all_products};

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/products", get(get_all_products))
        .route("/products", post(create_product))
        .route("/products/{id}", get(get_product))
        .route("/stocks", post(create_stock))
        .route("/stocks/{id}", get(get_stock))
        .route("/orders", post(create_order))
        .route("/orders/{id}/cancel", post(cancel_order))
        .route("/orders/{id}/confirm", post(confirm_order))
        .route("/orders/{id}/complete", post(complete_order))
        .layer(middleware::from_fn(log_request))
        .with_state(state)
}
