use ordering_system::{
    CancelOrderCommand, CancelOrderError, CancelOrderUseCase, Cancelled, Completed,
    ConfirmOrderCommand, ConfirmOrderUseCase, Confirmed, Database, InMemoryDatabase, Money, Order,
    OrderId, OrderItem, OrderReader, OrderRepository, Pending, Product, ProductId,
    ProductRepository, Stock, StockError, StockReader, StockRepository, UnitOfWork,
};
use uuid::Uuid;

#[tokio::test]
async fn cancel_pending_order() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_pending_order_does_not_change_stock() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.available(), 10);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_pending_order_without_stock() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_confirmed_order() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    confirm_order_use_case
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_confirmed_order_releases_stock() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    confirm_order_use_case
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.available(), 10);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_confirmed_order_with_multiple_items() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(product_id_1, 5, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 2, Money::new(200)).unwrap(),
    ];

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product B", Money::new(200)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id_1, 10))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id_2, 10))
        .await
        .unwrap();

    transaction
        .orders()
        .insert(Order::new(order_id, order_items.clone()).unwrap())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    confirm_order_use_case
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Cancelled> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(900));

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id_1);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.available(), 10);

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id_2);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.available(), 10);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_nonexistent_order_fails() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::OrderNotCancellableOrNotFound(order_id))
    );
}

#[tokio::test]
async fn cannot_cancel_completed_order() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let order = Order::new(order_id, order_items).unwrap();
    let completed_order = order.clone().confirm().complete();
    let stock = Stock::restore(product_id, 5, 0).unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.stocks().insert(stock.clone()).await.unwrap();
    transaction.orders().insert(order).await.unwrap();
    transaction
        .orders()
        .update(completed_order.clone())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::OrderNotCancellableOrNotFound(order_id))
    );

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Completed>(order_id)
            .await
            .unwrap(),
        Some(completed_order)
    );
    assert!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        Some(stock)
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cannot_cancel_order_twice() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();
    let other_order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let order = Order::new(order_id, order_items.clone()).unwrap();
    let other_order = Order::new(other_order_id, order_items).unwrap();
    let cancelled_order = order.clone().confirm().cancel();
    let other_confirmed_order = other_order.clone().confirm();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 20))
        .await
        .unwrap();

    transaction.orders().insert(order).await.unwrap();
    transaction.orders().insert(other_order).await.unwrap();
    transaction.commit().await.unwrap();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);
    confirm_order_use_case
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();
    confirm_order_use_case
        .execute(ConfirmOrderCommand {
            order_id: other_order_id,
        })
        .await
        .unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);
    cancel_order_use_case
        .execute(CancelOrderCommand { order_id })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();
    let stock = Stock::restore(product_id, 15, 5).unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap(),
        Some(cancelled_order.clone())
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        Some(stock.clone())
    );
    transaction.rollback().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::OrderNotCancellableOrNotFound(order_id))
    );

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap(),
        Some(cancelled_order)
    );
    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(other_order_id)
            .await
            .unwrap(),
        Some(other_confirmed_order)
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        Some(stock)
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_confirmed_order_without_stock_fails() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let order = Order::new(order_id, order_items).unwrap();
    let confirmed_order = order.clone().confirm();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.orders().insert(order).await.unwrap();
    transaction
        .orders()
        .update(confirmed_order.clone())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::StockNotFound(product_id))
    );

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap(),
        Some(confirmed_order)
    );
    assert!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        transaction
            .stocks()
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .is_none()
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cancel_order_with_insufficient_reserved_fails() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let order = Order::new(order_id, order_items).unwrap();
    let confirmed_order = order.clone().confirm();
    let stock = Stock::restore(product_id, 8, 2).unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.stocks().insert(stock.clone()).await.unwrap();
    transaction.orders().insert(order).await.unwrap();
    transaction
        .orders()
        .update(confirmed_order.clone())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::Stock(
            product_id,
            StockError::InsufficientReserved
        ))
    );

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap(),
        Some(confirmed_order)
    );
    assert!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        Some(stock)
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn failed_cancellation_rolls_back_all_changes() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::from_uuid(Uuid::from_u128(1));
    let product_id_2 = ProductId::from_uuid(Uuid::from_u128(2));
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(product_id_1, 5, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 4, Money::new(200)).unwrap(),
    ];

    let order = Order::new(order_id, order_items).unwrap();
    let confirmed_order = order.clone().confirm();
    let stock_1 = Stock::restore(product_id_1, 5, 5).unwrap();
    let stock_2 = Stock::restore(product_id_2, 8, 2).unwrap();

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product B", Money::new(200)))
        .await
        .unwrap();

    transaction.stocks().insert(stock_1.clone()).await.unwrap();
    transaction.stocks().insert(stock_2.clone()).await.unwrap();
    transaction.orders().insert(order).await.unwrap();
    transaction
        .orders()
        .update(confirmed_order.clone())
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut cancel_order_use_case = CancelOrderUseCase::new(&mut database);

    assert_eq!(
        cancel_order_use_case
            .execute(CancelOrderCommand { order_id })
            .await,
        Err(CancelOrderError::Stock(
            product_id_2,
            StockError::InsufficientReserved
        ))
    );

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap(),
        Some(confirmed_order)
    );
    assert!(
        transaction
            .orders()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        transaction
            .orders()
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id_1)
            .await
            .unwrap(),
        Some(stock_1)
    );
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(product_id_2)
            .await
            .unwrap(),
        Some(stock_2)
    );

    transaction.rollback().await.unwrap();
}
