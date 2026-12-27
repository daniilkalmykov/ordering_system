//! Run with DATABASE_URL set: cargo test --test postgres_use_cases_tests -- --ignored

use ordering_system::{
    CancelOrderCommand, CancelOrderError, CancelOrderUseCase, Cancelled, CompleteOrderCommand,
    CompleteOrderError, CompleteOrderUseCase, Completed, ConfirmOrderCommand, ConfirmOrderError,
    ConfirmOrderUseCase, Confirmed, CreateOrderCommand, CreateOrderError, CreateOrderItemCommand,
    CreateOrderUseCase, CreateProductCommand, CreateProductUseCase, CreateStockCommand,
    CreateStockError, CreateStockUseCase, Database, GetProductUseCase, GetStockUseCase,
    ListProductsUseCase, Money, OrderId, OrderReader, Pending, PostgresDatabase, Product,
    ProductId, ProductReader, ProductRepository, ReadDatabase, Status, Stock, StockError,
    StockReader, StockRepository, UnitOfWork,
};
use sqlx::PgPool;
use uuid::Uuid;

async fn create_product(db: &mut PostgresDatabase, name: &str, price: u64) -> ProductId {
    CreateProductUseCase::new(db)
        .execute(CreateProductCommand {
            name: name.to_owned(),
            price: Money::new(price),
        })
        .await
        .unwrap()
}

async fn create_stock(db: &mut PostgresDatabase, product_id: ProductId, initial_quantity: u32) {
    CreateStockUseCase::new(db)
        .execute(CreateStockCommand {
            product_id,
            initial_quantity,
        })
        .await
        .unwrap();
}

fn order_command(items: &[(ProductId, u32)]) -> CreateOrderCommand {
    CreateOrderCommand {
        items: items
            .iter()
            .map(|&(product_id, quantity)| CreateOrderItemCommand {
                product_id,
                quantity,
            })
            .collect(),
    }
}

async fn assert_stock(db: &impl ReadDatabase, id: ProductId, available: u32, reserved: u32) {
    assert_eq!(
        db.stock_reader().find_by_product_id(id).await,
        Ok(Some(Stock::restore(id, available, reserved).unwrap()))
    );
}

async fn assert_order<S: Status>(
    db: &impl ReadDatabase,
    id: OrderId,
    items: &[(ProductId, u32, u64)],
    total: u64,
) {
    let order = db
        .order_reader()
        .find_by_id::<S>(id)
        .await
        .unwrap()
        .unwrap_or_else(|| {
            panic!(
                "Expected order {id:?} in state {}",
                std::any::type_name::<S>()
            )
        });

    assert_eq!(*order.id(), id);
    assert_eq!(order.items().len(), items.len());
    for (item, &(product_id, quantity, price)) in order.items().iter().zip(items) {
        assert_eq!(*item.id(), product_id);
        assert_eq!(item.quantity(), quantity);
        assert_eq!(item.unit_price(), Money::new(price));
    }
    assert_eq!(order.total_price(), Money::new(total));
}

// A failed CreateOrder returns no ID. Each sqlx::test has a fresh database.
async fn assert_no_orders(pool: &PgPool) {
    let counts: (i64, i64) =
        sqlx::query_as("SELECT (SELECT COUNT(*) FROM orders), (SELECT COUNT(*) FROM order_items)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(
        counts,
        (0, 0),
        "unexpected (orders, order_items) row counts"
    );
}

struct TwoItemOrder {
    id: OrderId,
    first: ProductId,
    second: ProductId,
}

impl TwoItemOrder {
    async fn pending(db: &mut PostgresDatabase, second_available: u32) -> Self {
        // The successful write must precede the failing one even when stock
        // access is sorted by UUID. Keep the sequence trigger as evidence.
        let first = ProductId::from_uuid(Uuid::from_u128(1));
        let second = ProductId::from_uuid(Uuid::from_u128(2));
        let mut tx = db.begin().await.unwrap();
        for (id, name, price) in [(first, "Coffee", 250), (second, "Tea", 120)] {
            tx.products()
                .insert(Product::new(id, name, Money::new(price)))
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        create_stock(db, first, 10).await;
        create_stock(db, second, second_available).await;

        let id = CreateOrderUseCase::new(db)
            .execute(order_command(&[(first, 3), (second, 2)]))
            .await
            .unwrap();

        Self { id, first, second }
    }

    async fn confirmed(db: &mut PostgresDatabase) -> Self {
        let order = Self::pending(db, 8).await;
        ConfirmOrderUseCase::new(db)
            .execute(ConfirmOrderCommand { order_id: order.id })
            .await
            .unwrap();
        order.assert_state::<Confirmed>(db, (7, 3), (6, 2)).await;
        order
    }

    async fn with_short_second_reservation(db: &mut PostgresDatabase) -> Self {
        let order = Self::confirmed(db).await;

        // Leave only one of the two units reserved for the second item.
        let mut tx = db.begin().await.unwrap();
        let mut stock = tx
            .stocks()
            .find_by_product_id(order.second)
            .await
            .unwrap()
            .unwrap();
        stock.release(1).unwrap();
        tx.stocks().update(stock).await.unwrap();
        tx.commit().await.unwrap();

        order.assert_state::<Confirmed>(db, (7, 3), (7, 1)).await;
        order
    }

    // Each stock is (available, reserved). The order of the items matters for rollback.
    async fn assert_state<S: Status>(
        &self,
        db: &impl ReadDatabase,
        first: (u32, u32),
        second: (u32, u32),
    ) {
        assert_order::<S>(
            db,
            self.id,
            &[(self.first, 3, 250), (self.second, 2, 120)],
            990,
        )
        .await;
        assert_stock(db, self.first, first.0, first.1).await;
        assert_stock(db, self.second, second.0, second.1).await;
    }
}

// PostgreSQL sequence increments survive rollback. Install this only after setup so
// a failure on item two cannot pass the test if the first UPDATE was skipped.
async fn track_first_stock_update(pool: &PgPool) {
    sqlx::raw_sql(
        "CREATE SEQUENCE first_stock_updates;
         CREATE FUNCTION record_first_stock_update() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF EXISTS (
                 SELECT 1 FROM order_items
                 WHERE position = 0 AND product_id = NEW.product_id
                   AND quantity = abs(NEW.reserved - OLD.reserved)
             ) THEN
                 PERFORM nextval('first_stock_updates');
             END IF;
             RETURN NULL;
         END;
         $$;
         CREATE TRIGGER record_first_stock_update
         AFTER UPDATE ON stocks FOR EACH ROW EXECUTE FUNCTION record_first_stock_update();",
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn assert_first_stock_updated(pool: &PgPool) {
    let updated: bool = sqlx::query_scalar("SELECT is_called FROM first_stock_updates")
        .fetch_one(pool)
        .await
        .unwrap();
    assert!(updated, "the first reservation was never updated");
}

// CreateProduct and CreateStock

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_product_persists_product(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let id = create_product(&mut db, "Coffee", 250).await;

    assert_eq!(
        db.product_reader().find_by_id(id).await,
        Ok(Some(Product::new(id, "Coffee", Money::new(250))))
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_stock_persists_stock(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let id = create_product(&mut db, "Coffee", 250).await;

    create_stock(&mut db, id, 15).await;

    assert_stock(&db, id, 15, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_stock_for_missing_product_fails(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let missing = ProductId::new();

    let result = CreateStockUseCase::new(&mut db)
        .execute(CreateStockCommand {
            product_id: missing,
            initial_quantity: 15,
        })
        .await;

    assert_eq!(result, Err(CreateStockError::ProductNotFound(missing)));
    assert_eq!(
        db.stock_reader().find_by_product_id(missing).await,
        Ok(None)
    );
    assert_eq!(db.product_reader().find_by_id(missing).await, Ok(None));
}

// CreateOrder

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_persists_order_with_product_prices(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let first = create_product(&mut db, "Coffee", 250).await;
    let second = create_product(&mut db, "Tea", 120).await;

    let id = CreateOrderUseCase::new(&mut db)
        .execute(order_command(&[(first, 3), (second, 2)]))
        .await
        .unwrap();

    let items = [(first, 3, 250), (second, 2, 120)];
    assert_order::<Pending>(&db, id, &items, 990).await;

    // A later catalog price change must not alter the stored order.
    let repriced = Product::new(first, "Coffee", Money::new(400));
    let mut tx = db.begin().await.unwrap();
    tx.products().update(repriced.clone()).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        db.product_reader().find_by_id(first).await,
        Ok(Some(repriced))
    );
    assert_order::<Pending>(&db, id, &items, 990).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_with_missing_product_persists_nothing(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let first = create_product(&mut db, "Coffee", 250).await;
    let missing = ProductId::new();

    let result = CreateOrderUseCase::new(&mut db)
        .execute(order_command(&[(first, 3), (missing, 2)]))
        .await;

    assert_eq!(result, Err(CreateOrderError::ProductNotFound(missing)));
    assert_no_orders(&pool).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_with_inactive_product_persists_nothing(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let first = create_product(&mut db, "Coffee", 250).await;
    let inactive = ProductId::new();
    let mut product = Product::new(inactive, "Tea", Money::new(120));
    product.deactivate();
    let mut tx = db.begin().await.unwrap();
    tx.products().insert(product).await.unwrap();
    tx.commit().await.unwrap();

    let result = CreateOrderUseCase::new(&mut db)
        .execute(order_command(&[(first, 3), (inactive, 2)]))
        .await;

    assert_eq!(result, Err(CreateOrderError::ProductInactive(inactive)));
    assert_no_orders(&pool).await;
}

// ConfirmOrder

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_order_reserves_all_items(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::pending(&mut db, 8).await;
    order.assert_state::<Pending>(&db, (10, 0), (8, 0)).await;

    ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id: order.id })
        .await
        .unwrap();

    order.assert_state::<Confirmed>(&db, (7, 3), (6, 2)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_order_with_insufficient_second_stock_rolls_back_all_changes(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let order = TwoItemOrder::pending(&mut db, 1).await;
    order.assert_state::<Pending>(&db, (10, 0), (1, 0)).await;
    track_first_stock_update(&pool).await;

    let result = ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(ConfirmOrderError::Stock(
            order.second,
            StockError::InsufficientStock
        ))
    );
    assert_first_stock_updated(&pool).await;
    order.assert_state::<Pending>(&db, (10, 0), (1, 0)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_order_twice_does_not_reserve_twice(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::confirmed(&mut db).await;

    let result = ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(ConfirmOrderError::OrderNotPendingOrNotFound(order.id))
    );
    order.assert_state::<Confirmed>(&db, (7, 3), (6, 2)).await;
}

// CancelOrder

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_pending_order_does_not_change_stocks(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::pending(&mut db, 8).await;
    order.assert_state::<Pending>(&db, (10, 0), (8, 0)).await;

    CancelOrderUseCase::new(&mut db)
        .execute(CancelOrderCommand { order_id: order.id })
        .await
        .unwrap();

    order.assert_state::<Cancelled>(&db, (10, 0), (8, 0)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_confirmed_order_releases_all_reserved_stock(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::confirmed(&mut db).await;

    CancelOrderUseCase::new(&mut db)
        .execute(CancelOrderCommand { order_id: order.id })
        .await
        .unwrap();

    order.assert_state::<Cancelled>(&db, (10, 0), (8, 0)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_order_with_insufficient_second_reservation_rolls_back_all_changes(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let order = TwoItemOrder::with_short_second_reservation(&mut db).await;
    track_first_stock_update(&pool).await;

    let result = CancelOrderUseCase::new(&mut db)
        .execute(CancelOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(CancelOrderError::Stock(
            order.second,
            StockError::InsufficientReserved
        ))
    );
    assert_first_stock_updated(&pool).await;
    order.assert_state::<Confirmed>(&db, (7, 3), (7, 1)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_completed_order_is_rejected(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::confirmed(&mut db).await;
    CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand { order_id: order.id })
        .await
        .unwrap();
    order.assert_state::<Completed>(&db, (7, 0), (6, 0)).await;

    let result = CancelOrderUseCase::new(&mut db)
        .execute(CancelOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(CancelOrderError::OrderNotCancellableOrNotFound(order.id))
    );
    order.assert_state::<Completed>(&db, (7, 0), (6, 0)).await;
}

// CompleteOrder

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn complete_order_consumes_all_reserved_stock(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::confirmed(&mut db).await;

    CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand { order_id: order.id })
        .await
        .unwrap();

    order.assert_state::<Completed>(&db, (7, 0), (6, 0)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn complete_order_with_insufficient_second_reservation_rolls_back_all_changes(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let order = TwoItemOrder::with_short_second_reservation(&mut db).await;
    track_first_stock_update(&pool).await;

    let result = CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(CompleteOrderError::Stock(
            order.second,
            StockError::InsufficientReserved
        ))
    );
    assert_first_stock_updated(&pool).await;
    order.assert_state::<Confirmed>(&db, (7, 3), (7, 1)).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn complete_pending_order_is_rejected(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::pending(&mut db, 8).await;
    order.assert_state::<Pending>(&db, (10, 0), (8, 0)).await;

    let result = CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand { order_id: order.id })
        .await;

    assert_eq!(
        result,
        Err(CompleteOrderError::OrderNotConfirmedOrNotFound(order.id))
    );
    order.assert_state::<Pending>(&db, (10, 0), (8, 0)).await;
}

// Read use cases

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn get_product_returns_committed_product(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    create_product(&mut db, "Coffee", 250).await;
    let id = create_product(&mut db, "Tea", 120).await;

    let result = GetProductUseCase::new(db.product_reader())
        .execute(id)
        .await;

    assert_eq!(result, Ok(Some(Product::new(id, "Tea", Money::new(120)))));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn list_products_returns_committed_products(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let first = create_product(&mut db, "Coffee", 250).await;
    let second = create_product(&mut db, "Tea", 120).await;

    let products = ListProductsUseCase::new(db.product_reader())
        .execute()
        .await
        .unwrap();

    assert_eq!(products.len(), 2);
    assert!(products.contains(&Product::new(first, "Coffee", Money::new(250))));
    assert!(products.contains(&Product::new(second, "Tea", Money::new(120))));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn get_stock_returns_committed_stock(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool);
    let order = TwoItemOrder::confirmed(&mut db).await;

    let result = GetStockUseCase::new(db.stock_reader())
        .execute(order.second)
        .await;

    assert_eq!(
        result,
        Ok(Some(Stock::restore(order.second, 6, 2).unwrap()))
    );
}

// Full lifecycle

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn full_order_lifecycle(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let reader = PostgresDatabase::from_pool(pool);

    let product_id = CreateProductUseCase::new(&mut db)
        .execute(CreateProductCommand {
            name: "Coffee".to_owned(),
            price: Money::new(250),
        })
        .await
        .unwrap();
    assert_eq!(
        reader.product_reader().find_by_id(product_id).await,
        Ok(Some(Product::new(product_id, "Coffee", Money::new(250))))
    );
    assert_eq!(
        reader.stock_reader().find_by_product_id(product_id).await,
        Ok(None)
    );

    CreateStockUseCase::new(&mut db)
        .execute(CreateStockCommand {
            product_id,
            initial_quantity: 10,
        })
        .await
        .unwrap();
    assert_stock(&reader, product_id, 10, 0).await;

    let order_id = CreateOrderUseCase::new(&mut db)
        .execute(order_command(&[(product_id, 3)]))
        .await
        .unwrap();
    let items = [(product_id, 3, 250)];
    assert_order::<Pending>(&reader, order_id, &items, 750).await;
    assert_stock(&reader, product_id, 10, 0).await;

    ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();
    assert_order::<Confirmed>(&reader, order_id, &items, 750).await;
    assert_stock(&reader, product_id, 7, 3).await;

    CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();
    assert_order::<Completed>(&reader, order_id, &items, 750).await;
    assert_stock(&reader, product_id, 7, 0).await;
}

// 04. Verify exact positions as well as the order returned by the reader.
// ORDER BY position alone would hide gaps or a shift to one-based numbering.
async fn assert_positions<S: Status>(
    pool: &PgPool,
    db: &PostgresDatabase,
    order_id: OrderId,
    expected: [(ProductId, u32, u64); 2],
) {
    assert_order::<S>(db, order_id, &expected, 990).await;
    let rows: Vec<(i64, Uuid)> = sqlx::query_as(
        "SELECT position, product_id FROM order_items WHERE order_id = $1 ORDER BY position",
    )
    .bind(*order_id.as_uuid())
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [(0, *expected[0].0.as_uuid()), (1, *expected[1].0.as_uuid())]
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn stock_write_order_preserves_order_item_positions(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    let coffee = create_product(&mut db, "Coffee", 250).await;
    let tea = create_product(&mut db, "Tea", 120).await;
    create_stock(&mut db, coffee, 20).await;
    create_stock(&mut db, tea, 20).await;
    let xy = [(coffee, 3, 250), (tea, 2, 120)];
    let yx = [xy[1], xy[0]];
    let mut orders = Vec::new();
    for complete in [false, true] {
        for expected in [xy, yx] {
            let command = order_command(&expected.map(|(id, quantity, _)| (id, quantity)));
            let order_id = CreateOrderUseCase::new(&mut db)
                .execute(command)
                .await
                .unwrap();
            assert_positions::<Pending>(&pool, &db, order_id, expected).await;
            orders.push((order_id, expected, complete));
        }
    }
    // A catalog change must not reprice a position when the order is rewritten.
    sqlx::query("UPDATE products SET price = price + 100")
        .execute(&pool)
        .await
        .unwrap();
    for (order_id, expected, complete) in orders {
        ConfirmOrderUseCase::new(&mut db)
            .execute(ConfirmOrderCommand { order_id })
            .await
            .unwrap();
        assert_positions::<Confirmed>(&pool, &db, order_id, expected).await;
        if complete {
            CompleteOrderUseCase::new(&mut db)
                .execute(CompleteOrderCommand { order_id })
                .await
                .unwrap();
            assert_positions::<Completed>(&pool, &db, order_id, expected).await;
        } else {
            CancelOrderUseCase::new(&mut db)
                .execute(CancelOrderCommand { order_id })
                .await
                .unwrap();
            assert_positions::<Cancelled>(&pool, &db, order_id, expected).await;
        }
    }
    assert_stock(&db, coffee, 14, 0).await;
    assert_stock(&db, tea, 16, 0).await;
}
