//! Stage 5.2.3. Record the order of actual stock UPDATEs in an isolated SQLx database.
//! DATABASE_URL must point to a test server. Run with:
//! cargo test --locked --test postgres_stock_write_order_tests -- --include-ignored

use ordering_system::{
    CancelOrderCommand, CancelOrderUseCase, CompleteOrderCommand, CompleteOrderUseCase,
    ConfirmOrderCommand, ConfirmOrderUseCase, CreateOrderCommand, CreateOrderItemCommand,
    CreateOrderUseCase, Database, Money, OrderId, PostgresDatabase, Product, ProductId,
    ProductRepository, Stock, StockRepository, UnitOfWork,
};
use sqlx::PgPool;
use uuid::Uuid;

async fn check_writes(pool: &PgPool, expected: &[Uuid], step: &str) {
    let written: Vec<Uuid> =
        sqlx::query_scalar("SELECT product_id FROM stock_write_log ORDER BY seq")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(written, expected, "{step}");
    sqlx::query("DELETE FROM stock_write_log")
        .execute(pool)
        .await
        .unwrap();
}

async fn check_positions(pool: &PgPool, order_id: OrderId, positions: [Uuid; 3]) {
    let rows: Vec<(i64, Uuid)> = sqlx::query_as(
        "SELECT position, product_id FROM order_items WHERE order_id = $1 ORDER BY position",
    )
    .bind(*order_id.as_uuid())
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [(0, positions[0]), (1, positions[1]), (2, positions[2])]
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn postgres_records_same_stock_write_order_for_all_permutations(pool: PgPool) {
    let mut db = PostgresDatabase::from_pool(pool.clone());
    // Deliberately use IDs for which little-endian comparison would differ.
    let ids = [1, 256, 65536].map(Uuid::from_u128);
    let mut tx = db.begin().await.unwrap();
    for (i, id) in ids.into_iter().enumerate() {
        let product = ProductId::from_uuid(id);
        tx.products()
            .insert(Product::new(product, ["A", "B", "C"][i], Money::new(100)))
            .await
            .unwrap();
        tx.stocks().insert(Stock::new(product, 100)).await.unwrap();
    }
    tx.commit().await.unwrap();

    // This test database belongs to this invocation only. A regular table
    // lets the observer read committed trigger events via another connection.
    sqlx::raw_sql(
        "CREATE TABLE stock_write_log (
             seq BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
             product_id UUID NOT NULL
         );
         CREATE FUNCTION log_stock_write() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             INSERT INTO stock_write_log (product_id) VALUES (NEW.product_id);
             RETURN NULL;
         END;
         $$;
         CREATE TRIGGER log_stock_write AFTER UPDATE ON stocks
             FOR EACH ROW EXECUTE FUNCTION log_stock_write();",
    )
    .execute(&pool)
    .await
    .unwrap();

    let [a, b, c] = ids;
    for positions in [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ] {
        for action in ["cancel_pending", "cancel_confirmed", "complete"] {
            let items = positions
                .into_iter()
                .map(|id| CreateOrderItemCommand {
                    product_id: ProductId::from_uuid(id),
                    quantity: 1,
                })
                .collect();
            let order_id = CreateOrderUseCase::new(&mut db)
                .execute(CreateOrderCommand { items })
                .await
                .unwrap();
            check_positions(&pool, order_id, positions).await;
            check_writes(&pool, &[], "create").await;

            if action != "cancel_pending" {
                ConfirmOrderUseCase::new(&mut db)
                    .execute(ConfirmOrderCommand { order_id })
                    .await
                    .unwrap();
                check_writes(&pool, &ids, "confirm").await;
                check_positions(&pool, order_id, positions).await;
            }

            if action == "complete" {
                CompleteOrderUseCase::new(&mut db)
                    .execute(CompleteOrderCommand { order_id })
                    .await
                    .unwrap();
            } else {
                CancelOrderUseCase::new(&mut db)
                    .execute(CancelOrderCommand { order_id })
                    .await
                    .unwrap();
            }
            let expected: &[Uuid] = if action == "cancel_pending" {
                &[]
            } else {
                &ids
            };
            check_writes(&pool, expected, action).await;
            check_positions(&pool, order_id, positions).await;
        }
    }

    // Six completed orders consume one unit of each product.
    let stocks: Vec<(Uuid, i64, i64)> =
        sqlx::query_as("SELECT product_id, available, reserved FROM stocks ORDER BY product_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(stocks, ids.map(|id| (id, 94, 0)));
}
