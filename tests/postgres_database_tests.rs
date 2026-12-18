use ordering_system::PostgresDatabase;

#[tokio::test]
#[ignore = "Requires running PostgreSQL"]
async fn postgres_database_can_connect() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let database = PostgresDatabase::connect(&database_url, 5).await.unwrap();

    database.ping().await.unwrap();
}
