use ordering_system::{AppState, Config, build_router, run_server};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

mod telemetry;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::from_env()?;

    telemetry::init(config.log_level())?;

    tracing::debug!(
        max_connections = config.max_connections(),
        acquire_timeout_secs = config.acquire_timeout().as_secs(),
        "Database pool settings"
    );

    let pool = PgPoolOptions::new()
        .max_connections(config.max_connections())
        .acquire_timeout(config.acquire_timeout())
        .connect(config.database_url())
        .await?;

    tracing::info!("Connected to PostgreSQL");

    tracing::info!("Running database migrations");

    sqlx::migrate!("./migrations").run(&pool).await?;

    tracing::info!("Database schema is up to date");

    let app_state = AppState::new(pool.clone());
    let router = build_router(app_state);
    let listener = TcpListener::bind(config.server_addr()).await?;

    let address = listener.local_addr()?;
    tracing::info!(%address, "Server listening");

    run_server(listener, router).await?;

    tracing::info!("Closing database pool");

    pool.close().await;

    tracing::info!("Database pool closed");
    Ok(())
}
