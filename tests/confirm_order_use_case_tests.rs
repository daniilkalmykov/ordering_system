use ordering_system::{
    ConfirmOrderCommand, ConfirmOrderError, ConfirmOrderUseCase, Confirmed, Database,
    InMemoryDatabase, Money, Order, OrderId, OrderItem, OrderReader, OrderRepository, Pending,
    Product, ProductId, ProductRepository, Stock, StockError, StockReader, StockRepository,
    UnitOfWork,
};
use uuid::Uuid;

#[tokio::test]
async fn confirm_order_successfully() {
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

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Confirmed> = transaction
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
async fn confirm_order_reserves_stock() {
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

    let mut transaction = database.begin().await.unwrap();

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.reserved(), 5);
    assert_eq!(stock.available(), 5);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn confirm_order_with_multiple_items() {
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

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Confirmed> = transaction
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
    assert_eq!(stock.reserved(), 5);
    assert_eq!(stock.available(), 5);

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id_2);
    assert_eq!(stock.reserved(), 2);
    assert_eq!(stock.available(), 8);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn confirm_nonexistent_order_fails() {
    let mut database = InMemoryDatabase::new();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    let order_id = OrderId::new();

    assert_eq!(
        confirm_order_use_case
            .execute(ConfirmOrderCommand { order_id })
            .await,
        Err(ConfirmOrderError::OrderNotPendingOrNotFound(order_id))
    );
}

#[tokio::test]
async fn confirm_order_without_stock_fails() {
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

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    assert_eq!(
        confirm_order_use_case
            .execute(ConfirmOrderCommand { order_id })
            .await,
        Err(ConfirmOrderError::StockNotFound(product_id))
    );
}

#[tokio::test]
async fn confirm_order_with_insufficient_stock_fails() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let order_id = OrderId::new();

    let order_items = vec![OrderItem::new(product_id, 15, Money::new(100)).unwrap()];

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

    assert_eq!(
        confirm_order_use_case
            .execute(ConfirmOrderCommand { order_id })
            .await,
        Err(ConfirmOrderError::Stock(
            product_id,
            StockError::InsufficientStock
        ))
    );
}

#[tokio::test]
async fn failed_confirmation_rolls_back_all_changes() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::from_uuid(Uuid::from_u128(1));
    let product_id_2 = ProductId::from_uuid(Uuid::from_u128(2));
    let order_id = OrderId::new();

    let order_items = vec![
        OrderItem::new(product_id_1, 5, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 20, Money::new(200)).unwrap(),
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

    assert_eq!(
        Err(ConfirmOrderError::Stock(
            product_id_2,
            StockError::InsufficientStock
        )),
        confirm_order_use_case
            .execute(ConfirmOrderCommand { order_id })
            .await
    );

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Pending> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(4500));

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
}

#[tokio::test]
async fn cannot_confirm_order_twice() {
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

    let mut transaction = database.begin().await.unwrap();

    let order: Order<Confirmed> = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(order.total_price(), Money::new(500));

    transaction.rollback().await.unwrap();

    let mut confirm_order_use_case = ConfirmOrderUseCase::new(&mut database);

    assert_eq!(
        Err(ConfirmOrderError::OrderNotPendingOrNotFound(order_id)),
        confirm_order_use_case
            .execute(ConfirmOrderCommand { order_id })
            .await
    );

    let mut transaction = database.begin().await.unwrap();

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.reserved(), 5);
    assert_eq!(stock.available(), 5);
}
