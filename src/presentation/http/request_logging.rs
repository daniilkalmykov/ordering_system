use axum::{
    extract::{MatchedPath, Request},
    middleware::Next,
    response::Response,
};
use std::time::Instant;

pub(super) async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.extensions().get::<MatchedPath>().cloned();

    let start = Instant::now();

    let response = next.run(request).await;

    let status = response.status();
    let latency_ms = start.elapsed().as_millis();
    let path = path.as_ref().map_or("<unmatched>", MatchedPath::as_str);

    if status.is_server_error() {
        tracing::error!(
            %method,
            path,
            status = status.as_u16(),
            latency_ms,
            "HTTP request completed"
        );
    } else if status.is_client_error() {
        tracing::warn!(
            %method,
            path,
            status = status.as_u16(),
            latency_ms,
            "HTTP request completed"
        );
    } else {
        tracing::info!(
            %method,
            path,
            status = status.as_u16(),
            latency_ms,
            "HTTP request completed"
        );
    }

    response
}
