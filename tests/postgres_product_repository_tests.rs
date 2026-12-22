use ordering_system::{
    Money, PostgresProductRepository, PostgresSession, Product, ProductId, ProductReader,
    ProductRepository, RepositoryError,
};
use rust_decimal::Decimal;
use sqlx::PgPool;

fn repository(pool: &PgPool) -> PostgresProductRepository {
    PostgresProductRepository::new(PostgresSession::Pool(pool.clone()))
}

// Keep the read tests independent of ProductRepository::insert.
async fn seed_product(pool: &PgPool, product: &Product) {
    sqlx::query(
        "INSERT INTO products (id, name, price, is_active)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(*product.id().as_uuid())
    .bind(product.name())
    .bind(Decimal::from(product.price().as_minor_units()))
    .bind(product.is_active())
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_by_id_returns_existing_product(pool: PgPool) {
    let repository = repository(&pool);

    let product = Product::new(ProductId::new(), "Product 1", Money::new(100));
    let other_product = Product::new(ProductId::new(), "Product 2", Money::new(200));
    seed_product(&pool, &product).await;
    seed_product(&pool, &other_product).await;

    let result = repository.find_by_id(*product.id()).await.unwrap();

    assert_eq!(result, Some(product));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_by_id_returns_none(pool: PgPool) {
    let repository = repository(&pool);

    let product = Product::new(ProductId::new(), "Existing product", Money::new(100));
    seed_product(&pool, &product).await;

    let result = repository.find_by_id(ProductId::new()).await.unwrap();

    assert!(result.is_none());
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_inactive_product(pool: PgPool) {
    let repository = repository(&pool);

    let mut product = Product::new(ProductId::new(), "Inactive product", Money::new(100));
    product.deactivate();
    seed_product(&pool, &product).await;

    let result = repository
        .find_by_id(*product.id())
        .await
        .unwrap()
        .expect("Inactive product must be returned");

    assert!(!result.is_active());
    assert_eq!(result, product);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_all_returns_empty(pool: PgPool) {
    let repository = repository(&pool);

    let result = repository.find_all().await.unwrap();

    assert!(result.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_all_returns_all_products(pool: PgPool) {
    let repository = repository(&pool);

    let product = Product::new(ProductId::new(), "Product 1", Money::new(100));
    let mut inactive_product = Product::new(ProductId::new(), "Product 2", Money::new(200));
    inactive_product.deactivate();

    seed_product(&pool, &product).await;
    seed_product(&pool, &inactive_product).await;

    let result = repository.find_all().await.unwrap();

    assert_eq!(result.len(), 2);
    assert!(result.contains(&product));
    assert!(result.contains(&inactive_product));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_product_with_max_price(pool: PgPool) {
    let mut repository = repository(&pool);

    let product = Product::new(ProductId::new(), "Max price product", Money::new(u64::MAX));
    repository.insert(product.clone()).await.unwrap();

    let result = repository
        .find_by_id(*product.id())
        .await
        .unwrap()
        .expect("Product with maximum price must be returned");

    assert_eq!(result.price().as_minor_units(), u64::MAX);
    assert_eq!(result, product);
    assert_eq!(repository.find_all().await.unwrap(), vec![product]);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn insert_product(pool: PgPool) {
    let mut repository = repository(&pool);
    let id = ProductId::new();
    let product = Product::restore(id, "Coffee", Money::new(12_345), false);

    repository.insert(product.clone()).await.unwrap();

    let row: (String, Decimal, bool) =
        sqlx::query_as("SELECT name, price, is_active FROM products WHERE id = $1")
            .bind(*id.as_uuid())
            .fetch_one(&pool)
            .await
            .unwrap();

    assert_eq!(row, ("Coffee".to_owned(), Decimal::from(12_345), false));
    assert_eq!(repository.find_by_id(id).await, Ok(Some(product)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn duplicate_insert_preserves_product(pool: PgPool) {
    let mut repository = repository(&pool);
    let id = ProductId::new();
    let original = Product::new(id, "Original", Money::new(100));
    let duplicate = Product::restore(id, "Duplicate", Money::new(999), false);
    seed_product(&pool, &original).await;

    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(repository.find_by_id(id).await, Ok(Some(original)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_product(pool: PgPool) {
    let mut repository = repository(&pool);
    let id = ProductId::new();
    let original = Product::new(id, "Original", Money::new(100));
    let other = Product::new(ProductId::new(), "Other", Money::new(250));
    seed_product(&pool, &original).await;
    seed_product(&pool, &other).await;

    let updated = Product::restore(id, "Renamed", Money::new(321), false);
    repository.update(updated.clone()).await.unwrap();

    assert_eq!(repository.find_by_id(id).await, Ok(Some(updated)));
    assert_eq!(repository.find_by_id(*other.id()).await, Ok(Some(other)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_nonexistent_product(pool: PgPool) {
    let mut repository = repository(&pool);
    let id = ProductId::new();
    let missing = Product::new(id, "Missing", Money::new(100));

    assert_eq!(
        repository.update(missing).await,
        Err(RepositoryError::NotFound)
    );
    assert_eq!(repository.find_by_id(id).await, Ok(None));
}
