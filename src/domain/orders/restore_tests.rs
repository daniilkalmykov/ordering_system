use super::*;
use crate::{Money, ProductId};

#[test]
fn restore_pending() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::restore(OrderId::new(), order_items, "Pending");

    assert!(result.is_ok());

    let _order: Order<Pending> = result.unwrap();
}

#[test]
fn restore_confirmed() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::restore(OrderId::new(), order_items, "Confirmed");

    assert!(result.is_ok());

    let _order: Order<Confirmed> = result.unwrap();
}

#[test]
fn restore_completed() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::restore(OrderId::new(), order_items, "Completed");

    assert!(result.is_ok());

    let _order: Order<Completed> = result.unwrap();
}

#[test]
fn restore_cancelled() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::restore(OrderId::new(), order_items, "Cancelled");

    assert!(result.is_ok());

    let _order: Order<Cancelled> = result.unwrap();
}

#[test]
fn restore_mismatched_status() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::<Confirmed>::restore(OrderId::new(), order_items, "Cancelled");

    assert_eq!(result, Err(OrderError::StatusMismatch));
}

#[test]
fn restore_unknown_status() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::<Cancelled>::restore(OrderId::new(), order_items, "NewStatus");

    assert_eq!(result, Err(OrderError::StatusMismatch));
}

#[test]
fn restore_empty_order() {
    let order_items = vec![];
    let result = Order::<Pending>::restore(OrderId::new(), order_items, "Pending");

    assert_eq!(result, Err(OrderError::ZeroItemsPicked));
}

#[test]
fn restore_duplicate_items() {
    let product_id = ProductId::new();
    let order_items = vec![
        OrderItem::new(product_id, 1, Money::new(1)).unwrap(),
        OrderItem::new(product_id, 3, Money::new(3)).unwrap(),
    ];

    let result = Order::<Pending>::restore(OrderId::new(), order_items, "Pending");

    assert_eq!(result, Err(OrderError::DuplicateItems));
}

#[test]
fn restore_item_price_overflow() {
    let order_items = vec![OrderItem::new(ProductId::new(), 2, Money::new(u64::MAX)).unwrap()];

    let result = Order::<Pending>::restore(OrderId::new(), order_items, "Pending");

    assert_eq!(result, Err(OrderError::MaxMoneyReached));
}

#[test]
fn restore_total_price_overflow() {
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(u64::MAX - 1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(1)).unwrap(),
    ];

    let result = Order::<Pending>::restore(OrderId::new(), order_items, "Pending");

    assert_eq!(result, Err(OrderError::MaxMoneyReached));
}

#[test]
fn restore_preserves_id() {
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::new(order_id, order_items.clone());

    assert!(result.is_ok());

    let order: Order<Pending> = result.unwrap();

    let restored_order: Order<Pending> = Order::restore(order_id, order_items, "Pending").unwrap();

    assert_eq!(order.id(), restored_order.id());
}

#[test]
fn restore_preserves_items() {
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::new(order_id, order_items.clone());

    assert!(result.is_ok());

    let order: Order<Pending> = result.unwrap();

    let restored_order: Order<Pending> = Order::restore(order_id, order_items, "Pending").unwrap();

    assert_eq!(order.items(), restored_order.items());
}

#[test]
fn restore_calculates_total_price() {
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::new(order_id, order_items.clone());

    assert!(result.is_ok());

    let order: Order<Pending> = result.unwrap();

    let restored_order: Order<Pending> = Order::restore(order_id, order_items, "Pending").unwrap();

    assert_eq!(order.total_price(), restored_order.total_price());
    assert_eq!(restored_order.total_price(), Money::new(14));
}

#[test]
fn restored_confirmed_can_complete() {
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let result = Order::restore(order_id, order_items, "Confirmed");

    assert!(result.is_ok());

    let order: Order<Confirmed> = result.unwrap();

    let _complted_order = order.complete();
}
