use ordering_system::{
    Money, PostgresProductRepository, PostgresSession, PostgresStockRepository, Product, ProductId,
    ProductRepository, RepositoryError, Stock, StockReader, StockRepository,
};
use sqlx::PgPool;

async fn add_product(pool: &PgPool, name: &str) -> ProductId {
    let id = ProductId::new();
    PostgresProductRepository::new(PostgresSession::Pool(pool.clone()))
        .insert(Product::new(id, name, Money::new(300)))
        .await
        .unwrap();

    id
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn insert_and_find_stock(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    let stock = Stock::restore(id, 17, 3).unwrap();

    repository.insert(stock.clone()).await.unwrap();

    assert_eq!(repository.find_by_product_id(id).await, Ok(Some(stock)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_nonexistent_stock(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let other_id = add_product(&pool, "Tea").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    repository.insert(Stock::new(other_id, 10)).await.unwrap();

    assert_eq!(repository.find_by_product_id(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn duplicate_insert_preserves_stock(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    let original = Stock::restore(id, 12, 3).unwrap();
    repository.insert(original.clone()).await.unwrap();

    let duplicate = Stock::restore(id, 90, 10).unwrap();
    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(repository.find_by_product_id(id).await, Ok(Some(original)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_stock(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let other_id = add_product(&pool, "Tea").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    let other = Stock::new(other_id, 50);
    repository.insert(other.clone()).await.unwrap();
    let mut stock = Stock::new(id, 25);
    repository.insert(stock.clone()).await.unwrap();

    stock.reserve(7).unwrap();
    repository.update(stock).await.unwrap();

    assert_eq!(
        repository.find_by_product_id(id).await,
        Ok(Some(Stock::restore(id, 18, 7).unwrap()))
    );
    assert_eq!(
        repository.find_by_product_id(other_id).await,
        Ok(Some(other))
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_nonexistent_stock(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));

    assert_eq!(
        repository.update(Stock::new(id, 9)).await,
        Err(RepositoryError::NotFound)
    );
    assert_eq!(repository.find_by_product_id(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn insert_stock_for_missing_product(pool: PgPool) {
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    let missing = ProductId::new();

    assert_eq!(
        repository.insert(Stock::new(missing, 10)).await,
        Err(RepositoryError::InvalidData)
    );
    assert_eq!(repository.find_by_product_id(missing).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_stock_at_max_quantity(pool: PgPool) {
    let id = add_product(&pool, "Coffee").await;
    let mut repository = PostgresStockRepository::new(PostgresSession::Pool(pool));
    let mut stock = Stock::new(id, u32::MAX);

    repository.insert(stock.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_product_id(id).await,
        Ok(Some(stock.clone()))
    );

    stock.reserve(u32::MAX).unwrap();
    repository.update(stock.clone()).await.unwrap();
    assert_eq!(repository.find_by_product_id(id).await, Ok(Some(stock)));
}
