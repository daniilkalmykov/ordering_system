//! Shared fixtures for order and transaction tests.
use ordering_system::{Money, Order, OrderId, OrderItem, Pending, ProductId};
use sqlx::PgPool;

pub fn item(id: ProductId, quantity: u32, price: u64) -> OrderItem {
    OrderItem::new(id, quantity, Money::new(price)).unwrap()
}

pub fn order_with_missing_second_product(id: OrderId, existing: ProductId) -> Order<Pending> {
    // The first row is valid. Only the second row violates the product foreign key.
    Order::new(
        id,
        vec![item(existing, 7, 310), item(ProductId::new(), 2, 90)],
    )
    .unwrap()
}

pub async fn assert_no_order_rows(pool: &PgPool, id: OrderId) {
    // A typed lookup alone could miss an orphaned item or a header with a different status.
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM orders WHERE id = $1),
                (SELECT COUNT(*) FROM order_items WHERE order_id = $1)",
    )
    .bind(*id.as_uuid())
    .fetch_one(pool)
    .await
    .unwrap();

    assert_eq!(
        counts,
        (0, 0),
        "unexpected (orders, order_items) row counts"
    );
}
