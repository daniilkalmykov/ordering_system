use ordering_system::{
    Cancelled, Completed, Confirmed, InMemoryOrderRepository, Money, Order, OrderId, OrderItem,
    OrderReader, OrderRepository, Pending, ProductId, RepositoryError,
};

#[tokio::test]
async fn insert_pending_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);
}

#[tokio::test]
async fn find_pending_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    let _order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn find_nonexistent_order() {
    let order_repository = InMemoryOrderRepository::new();

    assert_eq!(
        Ok(None),
        order_repository.find_by_id::<Pending>(OrderId::new()).await
    );
}

#[tokio::test]
async fn find_order_with_wrong_status() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    assert_eq!(
        Ok(None),
        order_repository.find_by_id::<Completed>(order_id).await
    );
}

#[tokio::test]
async fn duplicate_order_rejected() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();
    let order_2 = Order::new(order_id, order_items.clone()).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);
    assert_eq!(
        Err(RepositoryError::AlreadyExists),
        order_repository.insert(order_2).await
    );
}

#[tokio::test]
async fn duplicate_insert_preserves_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];
    let order = Order::new(order_id, order_items.clone()).unwrap();

    let order_items_2 = vec![OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap()];
    let order_2 = Order::new(order_id, order_items_2).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);
    assert_eq!(
        Err(RepositoryError::AlreadyExists),
        order_repository.insert(order_2).await
    );

    assert_eq!(
        order_repository
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .unwrap()
            .items(),
        order_items
    );
}

#[tokio::test]
async fn update_nonexistent_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(
        Err(RepositoryError::NotFound),
        order_repository.update(order).await
    );
}

#[tokio::test]
async fn failed_update_preserves_repository() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    let missing_id = OrderId::new();
    let order_2 = Order::new(missing_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order.clone()).await);
    assert_eq!(
        Err(RepositoryError::NotFound),
        order_repository.update(order_2).await
    );

    assert_eq!(
        Ok(None),
        order_repository.find_by_id::<Pending>(missing_id).await
    );

    assert_eq!(
        order_repository
            .find_by_id(order_id)
            .await
            .unwrap()
            .unwrap(),
        order
    )
}

#[tokio::test]
async fn update_to_confirmed() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order.clone()).await);

    let confirmed_order = order.confirm();

    assert_eq!(Ok(()), order_repository.update(confirmed_order).await);

    let _order: Order<Confirmed> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn update_to_completed() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    let order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let confirmed_order = order.confirm();

    assert_eq!(
        Ok(()),
        order_repository.update(confirmed_order.clone()).await
    );

    let order: Order<Confirmed> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let completed_order = order.complete();

    assert_eq!(Ok(()), order_repository.update(completed_order).await);

    let _order: Order<Completed> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn cancel_pending_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order.clone()).await);

    let cancelled_order = order.cancel();

    assert_eq!(Ok(()), order_repository.update(cancelled_order).await);

    let _order: Order<Cancelled> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn cancel_confirmed_order() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    let order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let confirmed_order = order.confirm();

    assert_eq!(Ok(()), order_repository.update(confirmed_order).await);

    let order: Order<Confirmed> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let cancelled_order = order.cancel();

    assert_eq!(Ok(()), order_repository.update(cancelled_order).await);

    let _order: Order<Cancelled> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn old_status_unavailable() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order.clone()).await);

    let cancelled_order = order.cancel();

    assert_eq!(Ok(()), order_repository.update(cancelled_order).await);

    assert_eq!(
        Ok(None),
        order_repository.find_by_id::<Pending>(order_id).await
    );
}

#[tokio::test]
async fn roundtrip_preserves_id() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    assert_eq!(
        &order_id,
        order_repository
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .unwrap()
            .id()
    );
}

#[tokio::test]
async fn roundtrip_preserves_items() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    assert_eq!(
        &order_items,
        order_repository
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .unwrap()
            .items()
    );
}

#[tokio::test]
async fn roundtrip_preserves_total_price() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    assert_eq!(
        Money::new(14),
        order_repository
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .unwrap()
            .total_price()
    );
}

#[tokio::test]
async fn multiple_orders_are_independent() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    let order_id_2 = OrderId::new();
    let order_items_2 = vec![OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap()];

    let order_2 = Order::new(order_id_2, order_items_2).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order.clone()).await);
    assert_eq!(Ok(()), order_repository.insert(order_2).await);

    let confimed_order = order.confirm();

    assert_eq!(Ok(()), order_repository.update(confimed_order).await);

    let _order: Order<Confirmed> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let _order: Order<Pending> = order_repository
        .find_by_id(order_id_2)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn read_transition_without_update() {
    let mut order_repository = InMemoryOrderRepository::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();

    assert_eq!(Ok(()), order_repository.insert(order).await);

    let order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    let _cancelled_order = order.confirm().cancel();

    let _order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        Ok(None),
        order_repository.find_by_id::<Cancelled>(order_id).await
    );
}
