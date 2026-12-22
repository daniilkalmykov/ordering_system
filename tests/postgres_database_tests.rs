use ordering_system::{Database, PostgresDatabase, TransactionError};
use sqlx::PgPool;

#[tokio::test]
#[ignore = "Requires running PostgreSQL"]
async fn postgres_database_can_connect() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let database = PostgresDatabase::connect(&database_url, 5).await.unwrap();

    database.ping().await.unwrap();
}

#[sqlx::test(migrations = false)]
#[ignore = "Requires running PostgreSQL"]
async fn begin_returns_error_when_pool_is_closed(pool: PgPool) {
    let mut database = PostgresDatabase::from_pool(pool.clone());
    database.ping().await.unwrap();

    pool.close().await;

    assert!(matches!(
        database.begin().await,
        Err(TransactionError::BeginFailed)
    ));
}
