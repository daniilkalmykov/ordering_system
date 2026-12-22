#[path = "common/postgres.rs"]
mod postgres;

use ordering_system::{
    Cancelled, Completed, Confirmed, Money, Order, OrderId, OrderReader, OrderRepository, Pending,
    PostgresOrderRepository, PostgresProductRepository, PostgresSession, Product, ProductId,
    ProductRepository, RepositoryError,
};
use postgres::{assert_no_order_rows, item, order_with_missing_second_product};
use sqlx::PgPool;

fn repository(pool: &PgPool) -> PostgresOrderRepository {
    PostgresOrderRepository::new(PostgresSession::Pool(pool.clone()))
}

async fn add_product(pool: &PgPool, name: &str, price: u64) -> ProductId {
    let id = ProductId::new();
    PostgresProductRepository::new(PostgresSession::Pool(pool.clone()))
        .insert(Product::new(id, name, Money::new(price)))
        .await
        .unwrap();
    id
}

async fn pending_order(pool: &PgPool) -> Order<Pending> {
    let coffee = add_product(pool, "Coffee", 500).await;
    let tea = add_product(pool, "Tea", 400).await;
    // Order prices are historical snapshots and differ from the current catalog.
    Order::new(
        OrderId::new(),
        vec![item(tea, 3, 120), item(coffee, 2, 250)],
    )
    .unwrap()
}

async fn insert_pending(pool: &PgPool) -> (PostgresOrderRepository, Order<Pending>) {
    let mut repository = repository(pool);
    let order = pending_order(pool).await;
    repository.insert(order.clone()).await.unwrap();
    (repository, order)
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn insert_and_find_pending_order(pool: PgPool) {
    let (repository, expected) = insert_pending(&pool).await;

    let actual = repository
        .find_by_id::<Pending>(*expected.id())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(actual.total_price(), Money::new(860));
    assert_eq!(actual, expected);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_nonexistent_order(pool: PgPool) {
    let (repository, _) = insert_pending(&pool).await;

    assert_eq!(
        repository.find_by_id::<Pending>(OrderId::new()).await,
        Ok(None)
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_order_with_wrong_status(pool: PgPool) {
    let (repository, order) = insert_pending(&pool).await;
    let id = *order.id();

    assert_eq!(repository.find_by_id::<Confirmed>(id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Completed>(id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Cancelled>(id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Pending>(id).await, Ok(Some(order)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn duplicate_insert_preserves_order(pool: PgPool) {
    let (mut repository, original) = insert_pending(&pool).await;
    let id = *original.id();
    let other = add_product(&pool, "Milk", 180).await;
    let duplicate = Order::new(id, vec![item(other, 6, 180)]).unwrap();

    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repository.find_by_id::<Pending>(id).await,
        Ok(Some(original))
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_to_confirmed(pool: PgPool) {
    let (mut repository, pending) = insert_pending(&pool).await;
    let id = *pending.id();
    let confirmed = pending.confirm();

    repository.update(confirmed.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Confirmed>(id).await,
        Ok(Some(confirmed))
    );
    assert_eq!(repository.find_by_id::<Pending>(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_to_completed(pool: PgPool) {
    let (mut repository, pending) = insert_pending(&pool).await;
    let id = *pending.id();
    let confirmed = pending.confirm();
    repository.update(confirmed.clone()).await.unwrap();
    let completed = confirmed.complete();

    repository.update(completed.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Completed>(id).await,
        Ok(Some(completed))
    );
    assert_eq!(repository.find_by_id::<Confirmed>(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_pending_order(pool: PgPool) {
    let (mut repository, pending) = insert_pending(&pool).await;
    let id = *pending.id();
    let cancelled = pending.cancel();

    repository.update(cancelled.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Cancelled>(id).await,
        Ok(Some(cancelled))
    );
    assert_eq!(repository.find_by_id::<Pending>(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_confirmed_order(pool: PgPool) {
    let (mut repository, pending) = insert_pending(&pool).await;
    let id = *pending.id();
    let confirmed = pending.confirm();
    repository.update(confirmed.clone()).await.unwrap();
    let cancelled = confirmed.cancel();

    repository.update(cancelled.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Cancelled>(id).await,
        Ok(Some(cancelled))
    );
    assert_eq!(repository.find_by_id::<Confirmed>(id).await, Ok(None));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_nonexistent_order(pool: PgPool) {
    let mut repository = repository(&pool);
    let missing = pending_order(&pool).await;
    let id = *missing.id();

    assert_eq!(
        repository.update(missing.confirm()).await,
        Err(RepositoryError::NotFound)
    );
    assert_no_order_rows(&pool, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_replaces_order_contents(pool: PgPool) {
    let (mut repository, original) = insert_pending(&pool).await;
    let id = *original.id();
    let kept = *original.items()[1].id();
    let added = add_product(&pool, "Milk", 130).await;
    let replacement = Order::new(id, vec![item(kept, 8, 260), item(added, 1, 130)]).unwrap();

    repository.update(replacement.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Pending>(id).await,
        Ok(Some(replacement))
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn find_order_without_items_returns_invalid_data(pool: PgPool) {
    let repository = repository(&pool);
    let id = OrderId::new();
    sqlx::query("INSERT INTO orders (id, status) VALUES ($1, 'Pending')")
        .bind(*id.as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        repository.find_by_id::<Pending>(id).await,
        Err(RepositoryError::InvalidData)
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn insert_failure_is_atomic(pool: PgPool) {
    let mut repository = repository(&pool);
    let first = add_product(&pool, "Coffee", 310).await;
    let id = OrderId::new();
    let invalid = order_with_missing_second_product(id, first);

    assert_eq!(
        repository.insert(invalid).await,
        Err(RepositoryError::InvalidData)
    );

    assert_no_order_rows(&pool, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn update_failure_is_atomic(pool: PgPool) {
    let (mut repository, original) = insert_pending(&pool).await;
    let id = *original.id();
    let first = add_product(&pool, "Milk", 310).await;
    let invalid = order_with_missing_second_product(id, first).confirm();

    assert_eq!(
        repository.update(invalid).await,
        Err(RepositoryError::InvalidData)
    );

    assert_eq!(repository.find_by_id::<Confirmed>(id).await, Ok(None));
    assert_eq!(
        repository.find_by_id::<Pending>(id).await,
        Ok(Some(original))
    );
}
