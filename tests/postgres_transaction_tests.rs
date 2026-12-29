#[path = "common/postgres.rs"]
mod postgres;

use std::{sync::Arc, time::Duration};

use ordering_system::{
    ConfirmOrderCommand, ConfirmOrderError, ConfirmOrderUseCase, Confirmed, CreationKeyClaim,
    Database, IdempotencyKey, Money, Order, OrderCreationKeys, OrderId, OrderReader,
    OrderRepository, Pending, PostgresDatabase, PostgresSession, PostgresStockRepository,
    PostgresUnitOfWork, Product, ProductId, ProductReader, ProductRepository, ReadDatabase,
    RepositoryError, Stock, StockError, StockReader, StockRepository, TransactionError, UnitOfWork,
};
use postgres::{assert_no_order_rows, item, order_with_missing_second_product};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tokio::{
    sync::{Barrier, Mutex, oneshot},
    time::timeout,
};
use uuid::Uuid;

struct Purchase {
    product: Product,
    stock: Stock,
    order: Order<Pending>,
}

impl Purchase {
    fn new() -> Self {
        let id = ProductId::new();
        Self {
            product: Product::new(id, "Coffee", Money::new(500)),
            stock: Stock::new(id, 15),
            order: Order::new(OrderId::new(), vec![item(id, 3, 500)]).unwrap(),
        }
    }

    async fn insert(&self, tx: &mut PostgresUnitOfWork) {
        tx.products().insert(self.product.clone()).await.unwrap();
        tx.stocks().insert(self.stock.clone()).await.unwrap();
        tx.orders().insert(self.order.clone()).await.unwrap();
    }

    async fn commit_new(db: &mut PostgresDatabase) -> Self {
        let purchase = Self::new();
        let mut tx = db.begin().await.unwrap();
        purchase.insert(&mut tx).await;
        tx.commit().await.unwrap();
        purchase
    }

    async fn assert_visible_in(&self, tx: &mut PostgresUnitOfWork) {
        let id = *self.product.id();
        assert_eq!(
            tx.products().find_by_id(id).await,
            Ok(Some(self.product.clone()))
        );
        assert_eq!(
            tx.stocks().find_by_product_id(id).await,
            Ok(Some(self.stock.clone()))
        );
        assert_eq!(
            tx.orders().find_by_id::<Pending>(*self.order.id()).await,
            Ok(Some(self.order.clone()))
        );
    }

    async fn update_and_verify(&self, tx: &mut PostgresUnitOfWork) {
        let id = *self.product.id();
        let order_id = *self.order.id();
        let product = Product::restore(id, "Decaf", Money::new(650), false);
        let mut stock = self.stock.clone();
        stock.reserve(4).unwrap();
        let order = Order::new(order_id, vec![item(id, 4, 650)])
            .unwrap()
            .confirm();

        tx.products().update(product.clone()).await.unwrap();
        tx.stocks().update(stock.clone()).await.unwrap();
        tx.orders().update(order.clone()).await.unwrap();

        // A no-op update must not make a rollback test pass.
        assert_eq!(tx.products().find_by_id(id).await, Ok(Some(product)));
        assert_eq!(tx.stocks().find_by_product_id(id).await, Ok(Some(stock)));
        assert_eq!(
            tx.orders().find_by_id::<Confirmed>(order_id).await,
            Ok(Some(order))
        );
        assert_eq!(tx.orders().find_by_id::<Pending>(order_id).await, Ok(None));
    }

    async fn assert_persisted(&self, db: &PostgresDatabase) {
        let id = *self.product.id();
        assert_eq!(
            db.product_reader().find_by_id(id).await,
            Ok(Some(self.product.clone()))
        );
        assert_eq!(
            db.stock_reader().find_by_product_id(id).await,
            Ok(Some(self.stock.clone()))
        );
        assert_eq!(
            db.order_reader()
                .find_by_id::<Pending>(*self.order.id())
                .await,
            Ok(Some(self.order.clone()))
        );
    }

    async fn assert_absent(&self, db: &PostgresDatabase, pool: &PgPool) {
        let id = *self.product.id();
        assert_eq!(db.product_reader().find_by_id(id).await, Ok(None));
        assert_eq!(db.stock_reader().find_by_product_id(id).await, Ok(None));
        assert_no_order_rows(pool, *self.order.id()).await;
    }
}

// A spare connection could hide a leaked transaction. Bound the wait on this pool.
async fn single_connection(options: PgPoolOptions, connect: PgConnectOptions) -> PgPool {
    options
        .max_connections(1)
        .idle_timeout(None)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(connect)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn commit_persists_all_repositories(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let purchase = Purchase::new();

    let mut tx = db.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    tx.commit().await.unwrap();

    purchase.assert_persisted(&db).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn rollback_discards_all_inserts(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let purchase = Purchase::new();
    let mut tx = db.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    purchase.assert_visible_in(&mut tx).await;

    tx.rollback().await.unwrap();

    purchase.assert_absent(&db, &pool).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn drop_discards_all_inserts(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let purchase = Purchase::new();
    let mut tx = db.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    purchase.assert_visible_in(&mut tx).await;

    drop(tx);

    purchase.assert_absent(&db, &pool).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn rollback_restores_all_updates(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let original = Purchase::commit_new(&mut db).await;
    let mut tx = db.begin().await.unwrap();
    original.update_and_verify(&mut tx).await;

    tx.rollback().await.unwrap();

    original.assert_persisted(&db).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn drop_restores_all_updates(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let original = Purchase::commit_new(&mut db).await;
    let mut tx = db.begin().await.unwrap();
    original.update_and_verify(&mut tx).await;

    drop(tx);

    original.assert_persisted(&db).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn transaction_reads_its_own_writes(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let purchase = Purchase::new();
    let mut tx = db.begin().await.unwrap();

    purchase.insert(&mut tx).await;
    purchase.assert_visible_in(&mut tx).await;
    purchase.update_and_verify(&mut tx).await;

    tx.rollback().await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn uncommitted_changes_are_invisible_to_other_connection(pool: PgPool) {
    let mut writer = PostgresDatabase::from_pool(pool.clone());
    let reader = PostgresDatabase::from_pool(pool.clone());
    let purchase = Purchase::new();
    let mut tx = writer.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    purchase.assert_visible_in(&mut tx).await;

    // The writer holds its connection until commit, so pooled reads must use another one.
    purchase.assert_absent(&reader, &pool).await;
    tx.commit().await.unwrap();
    purchase.assert_persisted(&reader).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn rollback_does_not_affect_previous_commit(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let committed = Purchase::commit_new(&mut db).await;
    let later = Purchase::new();

    let mut tx = db.begin().await.unwrap();
    later.insert(&mut tx).await;
    tx.rollback().await.unwrap();

    committed.assert_persisted(&db).await;
    later.assert_absent(&db, &pool).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn database_is_reusable_after_rollback(options: PgPoolOptions, connect: PgConnectOptions) {
    let pool = single_connection(options, connect).await;
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let purchase = Purchase::new();
    let mut tx = db.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    tx.rollback().await.unwrap();

    // Reuse the same primary keys, so stale writes cause a duplicate-key failure.
    let mut next = db.begin().await.unwrap();
    purchase.insert(&mut next).await;
    next.commit().await.unwrap();
    purchase.assert_persisted(&db).await;
    pool.close().await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn database_is_reusable_after_drop(options: PgPoolOptions, connect: PgConnectOptions) {
    let pool = single_connection(options, connect).await;
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let purchase = Purchase::new();
    let mut tx = db.begin().await.unwrap();
    purchase.insert(&mut tx).await;
    drop(tx);

    let mut next = db.begin().await.unwrap();
    purchase.insert(&mut next).await;
    next.commit().await.unwrap();
    purchase.assert_persisted(&db).await;
    pool.close().await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn failed_transaction_preserves_all_stocks(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let first = ProductId::from_uuid(Uuid::from_u128(1));
    let second = ProductId::from_uuid(Uuid::from_u128(2));
    let first_stock = Stock::restore(first, 10, 2).unwrap();
    let second_stock = Stock::restore(second, 1, 3).unwrap();
    let order_id = OrderId::new();
    let order = Order::new(order_id, vec![item(first, 4, 100), item(second, 2, 200)]).unwrap();

    let mut setup = db.begin().await.unwrap();
    setup
        .products()
        .insert(Product::new(first, "Coffee", Money::new(100)))
        .await
        .unwrap();
    setup
        .products()
        .insert(Product::new(second, "Tea", Money::new(200)))
        .await
        .unwrap();
    setup.stocks().insert(first_stock.clone()).await.unwrap();
    setup.stocks().insert(second_stock.clone()).await.unwrap();
    setup.orders().insert(order.clone()).await.unwrap();
    setup.commit().await.unwrap();

    // ConfirmOrderUseCase writes the first reservation before trying the second.
    let result = ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id })
        .await;

    assert_eq!(
        result,
        Err(ConfirmOrderError::Stock(
            second,
            StockError::InsufficientStock
        ))
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(first).await,
        Ok(Some(first_stock))
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(second).await,
        Ok(Some(second_stock))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Pending>(order_id).await,
        Ok(Some(order))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Confirmed>(order_id).await,
        Ok(None)
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn failed_order_insert_rolls_back_only_savepoint(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let id = ProductId::new();
    let product = Product::new(id, "Coffee", Money::new(310));
    let order_id = OrderId::new();
    let invalid = order_with_missing_second_product(order_id, id);

    let mut tx = db.begin().await.unwrap();
    tx.products().insert(product.clone()).await.unwrap();

    assert_eq!(
        tx.orders().insert(invalid).await,
        Err(RepositoryError::InvalidData)
    );

    // The outer transaction must retain prior writes and still accept new ones.
    assert_eq!(
        tx.products().find_by_id(id).await,
        Ok(Some(product.clone()))
    );
    assert_eq!(tx.orders().find_by_id::<Pending>(order_id).await, Ok(None));
    let stock = Stock::new(id, 12);
    tx.stocks().insert(stock.clone()).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(db.product_reader().find_by_id(id).await, Ok(Some(product)));
    assert_eq!(
        db.stock_reader().find_by_product_id(id).await,
        Ok(Some(stock))
    );
    assert_no_order_rows(&pool, order_id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn failed_order_update_rolls_back_only_savepoint(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let original = Purchase::commit_new(&mut db).await;
    let order_id = *original.order.id();
    let id = ProductId::new();
    let product = Product::new(id, "Tea", Money::new(310));
    let invalid = order_with_missing_second_product(order_id, id).confirm();

    let mut tx = db.begin().await.unwrap();
    tx.products().insert(product.clone()).await.unwrap();

    assert_eq!(
        tx.orders().update(invalid).await,
        Err(RepositoryError::InvalidData)
    );

    assert_eq!(
        tx.orders().find_by_id::<Pending>(order_id).await,
        Ok(Some(original.order.clone()))
    );
    assert_eq!(
        tx.orders().find_by_id::<Confirmed>(order_id).await,
        Ok(None)
    );
    let stock = Stock::new(id, 12);
    tx.stocks().insert(stock.clone()).await.unwrap();
    tx.commit().await.unwrap();

    original.assert_persisted(&db).await;
    assert_eq!(
        db.order_reader().find_by_id::<Confirmed>(order_id).await,
        Ok(None)
    );
    assert_eq!(db.product_reader().find_by_id(id).await, Ok(Some(product)));
    assert_eq!(
        db.stock_reader().find_by_product_id(id).await,
        Ok(Some(stock))
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn commit_releases_connection_to_pool(options: PgPoolOptions, connect: PgConnectOptions) {
    let pool = single_connection(options, connect).await;
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let before: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();

    let mut tx = db.begin().await.unwrap();
    assert!(
        pool.try_acquire().is_none(),
        "the only connection should be busy"
    );
    let purchase = Purchase::new();
    purchase.insert(&mut tx).await;
    tx.commit().await.unwrap();

    let after: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(after, before, "the same backend should be reusable");
    purchase.assert_persisted(&db).await;
    pool.close().await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn commit_aborted_transaction_returns_error(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let mut tx = db.begin().await.unwrap();
    let id = ProductId::new();
    tx.products()
        .insert(Product::new(id, "Coffee", Money::new(100)))
        .await
        .unwrap();

    // Stock inserts use the outer transaction directly, without an order savepoint.
    let missing = ProductId::new();
    assert_eq!(
        tx.stocks().insert(Stock::new(missing, 1)).await,
        Err(RepositoryError::InvalidData)
    );

    let result = tx.commit().await;

    // PostgreSQL can return a ROLLBACK command tag even when COMMIT returns no SQL error.
    assert_eq!(db.product_reader().find_by_id(id).await, Ok(None));
    assert_eq!(
        db.stock_reader().find_by_product_id(missing).await,
        Ok(None)
    );
    assert_eq!(result, Err(TransactionError::CommitFailed));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn stale_stock_update_cannot_overwrite_a_committed_reservation(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let mut other = PostgresDatabase::from_pool(pool);
    let purchase = Purchase::commit_new(&mut db).await;
    let id = *purchase.product.id();

    // Both transactions read the same stock before either writes.
    let mut first = db.begin().await.unwrap();
    let mut second = other.begin().await.unwrap();
    let mut current = first
        .stocks()
        .find_by_product_id(id)
        .await
        .unwrap()
        .unwrap();
    let mut stale = second
        .stocks()
        .find_by_product_id(id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current, stale);

    current.reserve(purchase.stock.available()).unwrap();
    stale.reserve(1).unwrap();
    first.stocks().update(current.clone()).await.unwrap();
    first.commit().await.unwrap();

    assert_eq!(
        second.stocks().update(stale).await,
        Err(RepositoryError::Conflict)
    );
    second.rollback().await.unwrap();
    assert_eq!(
        db.stock_reader().find_by_product_id(id).await,
        Ok(Some(current))
    );
}

// Stage 5.2.1. There is no retry loop at the repository boundary.
async fn reserve_from_snapshot(
    db: &mut PostgresDatabase,
    id: ProductId,
    quantity: u32,
    barrier: &Barrier,
) -> Result<(), RepositoryError> {
    let mut tx = db.begin().await.unwrap();
    let mut stock = tx.stocks().find_by_product_id(id).await.unwrap().unwrap();
    assert_eq!((stock.available(), stock.reserved()), (15, 0));
    stock.reserve(quantity).unwrap();

    // Neither UPDATE may run until both branches have read the original row.
    barrier.wait().await;
    match tx.stocks().update(stock).await {
        Ok(()) => {
            tx.commit().await.expect("winning reservation must commit");
            Ok(())
        }
        Err(error) => {
            tx.rollback()
                .await
                .expect("failed reservation must roll back");
            Err(error)
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_reservations_from_same_snapshot(pool: PgPool) {
    assert!(pool.options().get_max_connections() >= 2);
    let mut a = PostgresDatabase::from_pool(pool.clone());
    let mut b = PostgresDatabase::from_pool(pool);
    let purchase = Purchase::commit_new(&mut a).await;
    let id = *purchase.product.id();
    let barrier = Barrier::new(2);

    let results = timeout(Duration::from_secs(10), async {
        tokio::join!(
            reserve_from_snapshot(&mut a, id, 10, &barrier),
            reserve_from_snapshot(&mut b, id, 8, &barrier),
        )
    })
    .await
    .expect("both reservations must finish within 10 seconds");

    let (available, reserved) = match results {
        (Ok(()), Err(RepositoryError::Conflict)) => (5, 10),
        (Err(RepositoryError::Conflict), Ok(())) => (7, 8),
        other => panic!("expected one committed update and one conflict, got {other:?}"),
    };
    assert_eq!(
        a.stock_reader().find_by_product_id(id).await,
        Ok(Some(Stock::restore(id, available, reserved).unwrap()))
    );
}

// Stage 5.2.2. Wrap the same SQLx transaction as PostgresUnitOfWork so the
// final statement can expose SQLSTATE before map_sqlx_error erases it.
async fn reserve_in_opposite_order(
    pool: &PgPool,
    first: ProductId,
    second: ProductId,
    quantity: u32,
    barrier: &Barrier,
) -> Result<(), sqlx::Error> {
    let tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ")
        .await
        .unwrap();
    let shared = Arc::new(Mutex::new(tx));
    let mut stocks = PostgresStockRepository::new(PostgresSession::Transaction(shared.clone()));
    let mut x = stocks.find_by_product_id(first).await.unwrap().unwrap();
    let mut y = stocks.find_by_product_id(second).await.unwrap().unwrap();
    for stock in [&mut x, &mut y] {
        assert_eq!((stock.available(), stock.reserved()), (10, 0));
        stock.reserve(quantity).unwrap();
    }
    stocks.update(x).await.unwrap();
    drop(stocks);
    let mut tx = Arc::into_inner(shared).unwrap().into_inner();

    // Each branch owns one row lock. Either one can be the deadlock victim.
    barrier.wait().await;
    let result =
        sqlx::query("UPDATE stocks SET available = $1, reserved = $2 WHERE product_id = $3")
            .bind(i64::from(y.available()))
            .bind(i64::from(y.reserved()))
            .bind(*second.as_uuid())
            .execute(&mut *tx)
            .await;

    match result {
        Ok(done) => {
            assert_eq!(done.rows_affected(), 1);
            tx.commit().await.unwrap();
            Ok(())
        }
        Err(error) => {
            tx.rollback().await.unwrap();
            Err(error)
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn deadlock_aborts_one_transaction_and_rolls_back_all_writes(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let [x, y] = [ProductId::new(), ProductId::new()];
    let mut setup = db.begin().await.unwrap();
    for id in [x, y] {
        setup
            .products()
            .insert(Product::new(id, "Tea", Money::new(120)))
            .await
            .unwrap();
        setup.stocks().insert(Stock::new(id, 10)).await.unwrap();
    }
    setup.commit().await.unwrap();

    let barrier = Barrier::new(2);
    let results = timeout(Duration::from_secs(10), async {
        tokio::join!(
            reserve_in_opposite_order(&pool, x, y, 1, &barrier),
            reserve_in_opposite_order(&pool, y, x, 2, &barrier),
        )
    })
    .await
    .expect("PostgreSQL must break the deadlock before the test timeout");

    let (reserved, victim) = match results {
        (Ok(()), Err(error)) => (1, error),
        (Err(error), Ok(())) => (2, error),
        other => panic!("expected exactly one deadlock victim, got {other:?}"),
    };
    let error = victim
        .as_database_error()
        .expect("expected a PostgreSQL error");
    assert_eq!(error.code().as_deref(), Some("40P01"), "{victim}");
    for id in [x, y] {
        assert_eq!(
            db.stock_reader().find_by_product_id(id).await,
            Ok(Some(Stock::restore(id, 10 - reserved, reserved).unwrap()))
        );
    }
}

// Stage 5.4. Abort a task while it owns the only connection, before COMMIT.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn pool_is_reusable_after_cancelled_transaction(
    options: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let pool = single_connection(options, connect).await;
    let mut writer = PostgresDatabase::from_pool(pool.clone());
    let (ready, written) = oneshot::channel();
    let (_permit, wait_for_permit) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let purchase = Purchase::new();
        let mut tx = writer.begin().await.unwrap();
        purchase.insert(&mut tx).await;
        purchase.assert_visible_in(&mut tx).await;
        assert!(ready.send(purchase).is_ok());
        wait_for_permit.await.unwrap();
        tx.commit().await.unwrap();
    });

    let limit = Duration::from_secs(10);
    let purchase = timeout(limit, written)
        .await
        .expect("writer stalled")
        .unwrap();
    assert!(pool.try_acquire().is_none());
    task.abort();
    let error = timeout(limit, task)
        .await
        .expect("writer failed to stop")
        .unwrap_err();
    assert!(error.is_cancelled(), "writer panicked: {error}");

    timeout(limit, async {
        let mut db = PostgresDatabase::from_pool(pool.clone());
        let mut next = db.begin().await.unwrap();
        let id = *purchase.product.id();
        assert_eq!(next.products().find_by_id(id).await, Ok(None));
        assert_eq!(next.stocks().find_by_product_id(id).await, Ok(None));
        assert_eq!(
            next.orders()
                .find_by_id::<Pending>(*purchase.order.id())
                .await,
            Ok(None)
        );
        // Reuse all primary keys and prove the new transaction can commit.
        purchase.insert(&mut next).await;
        next.commit().await.unwrap();
        purchase.assert_persisted(&db).await;
        pool.close().await;
    })
    .await
    .expect("the pool did not recover after cancellation");
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn deferred_fk_fails_commit_and_releases_key(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let key = IdempotencyKey::new("deferred-fk".to_owned()).unwrap();
    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let mut tx = db.begin().await.unwrap();
    assert_eq!(
        tx.orders()
            .claim_creation_key(&key, &[(product_id, 2)], order_id)
            .await,
        Ok(CreationKeyClaim::Claimed)
    );

    // Deliberately omit the order so the deferred foreign key fails at COMMIT.
    assert_eq!(tx.commit().await, Err(TransactionError::CommitFailed));

    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_creation_keys WHERE request_key = $1")
            .bind(key.as_str())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 0);

    let mut next = db.begin().await.unwrap();
    assert_eq!(
        next.orders()
            .claim_creation_key(&key, &[(product_id, 3)], order_id)
            .await,
        Ok(CreationKeyClaim::Claimed)
    );
    next.rollback().await.unwrap();
}
