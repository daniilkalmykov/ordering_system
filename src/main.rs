use std::time::Duration;

use ordering_system::{AppState, build_router, run_server};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&url)
        .await?;

    let app_state = AppState::new(pool.clone());
    let router = build_router(app_state);
    let listener = TcpListener::bind("127.0.0.1:3000").await?;

    run_server(listener, router).await?;

    pool.close().await;

    Ok(())
}
