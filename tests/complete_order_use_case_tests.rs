use ordering_system::{
    Cancelled, CompleteOrderCommand, CompleteOrderError, CompleteOrderUseCase, Completed,
    Confirmed, Database, InMemoryDatabase, Money, Order, OrderId, OrderItem, OrderReader,
    OrderRepository, Pending, Product, ProductId, ProductRepository, Status, Stock, StockError,
    StockReader, StockRepository, UnitOfWork,
};
use uuid::Uuid;

async fn seed_pending_order(
    database: &mut InMemoryDatabase,
    items: &[OrderItem],
    stocks: &[Stock],
) -> Order<Pending> {
    let order = Order::new(OrderId::new(), items.to_vec()).unwrap();
    let mut transaction = database.begin().await.unwrap();

    for item in items {
        transaction
            .products()
            .insert(Product::new(*item.id(), "Product", item.unit_price()))
            .await
            .unwrap();
    }

    for stock in stocks {
        transaction.stocks().insert(stock.clone()).await.unwrap();
    }

    transaction.orders().insert(order.clone()).await.unwrap();
    transaction.commit().await.unwrap();

    order
}

async fn persist_order_state<S: Status>(database: &mut InMemoryDatabase, order: Order<S>) {
    let mut transaction = database.begin().await.unwrap();
    transaction.orders().update(order).await.unwrap();
    transaction.commit().await.unwrap();
}

async fn seed_confirmed_order(
    database: &mut InMemoryDatabase,
    items: &[OrderItem],
    stocks: &[Stock],
) -> OrderId {
    let order = seed_pending_order(database, items, stocks).await;
    let order_id = *order.id();
    persist_order_state(database, order.confirm()).await;
    order_id
}

async fn assert_order<S: Status>(
    database: &mut InMemoryDatabase,
    order_id: OrderId,
    items: &[OrderItem],
    total_price: Money,
) {
    let mut transaction = database.begin().await.unwrap();
    let order = transaction
        .orders()
        .find_by_id::<S>(order_id)
        .await
        .unwrap()
        .expect("Order must exist in the expected state");

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), items);
    assert_eq!(order.total_price(), total_price);

    transaction.rollback().await.unwrap();
}

async fn assert_stock(
    database: &mut InMemoryDatabase,
    product_id: ProductId,
    available: u32,
    reserved: u32,
) {
    let mut transaction = database.begin().await.unwrap();
    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .expect("Stock must exist");

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.available(), available);
    assert_eq!(stock.reserved(), reserved);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn complete_confirmed_order() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let stocks = [Stock::restore(product_id, 5, 5).unwrap()];
    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    complete_order_use_case
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();

    assert_order::<Completed>(&mut database, order_id, &items, Money::new(500)).await;

    let mut transaction = database.begin().await.unwrap();

    assert!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn complete_order_consumes_reserved_stock() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    let stocks = [Stock::restore(product_id, 10, 8).unwrap()];
    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    complete_order_use_case
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();

    assert_stock(&mut database, product_id, 10, 3).await;
    assert_order::<Completed>(&mut database, order_id, &items, Money::new(500)).await;
}

#[tokio::test]
async fn complete_order_with_multiple_items() {
    let mut database = InMemoryDatabase::new();
    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();
    let items = vec![
        OrderItem::new(product_id_1, 5, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 2, Money::new(200)).unwrap(),
    ];
    let stocks = [
        Stock::restore(product_id_1, 5, 5).unwrap(),
        Stock::restore(product_id_2, 8, 4).unwrap(),
    ];
    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    complete_order_use_case
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();

    assert_order::<Completed>(&mut database, order_id, &items, Money::new(900)).await;
    assert_stock(&mut database, product_id_1, 5, 0).await;
    assert_stock(&mut database, product_id_2, 8, 2).await;
}

#[tokio::test]
async fn complete_nonexistent_order_fails() {
    let mut database = InMemoryDatabase::new();
    let order_id = OrderId::new();

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::OrderNotConfirmedOrNotFound(order_id))
    );

    let mut transaction = database.begin().await.unwrap();
    assert!(
        transaction
            .orders()
            .find_by_id::<Completed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn cannot_complete_pending_order() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    let stocks = [Stock::restore(product_id, 10, 5).unwrap()];
    let order = seed_pending_order(&mut database, &items, &stocks).await;
    let order_id = *order.id();

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::OrderNotConfirmedOrNotFound(order_id))
    );

    assert_order::<Pending>(&mut database, order_id, &items, Money::new(500)).await;
    assert_stock(&mut database, product_id, 10, 5).await;
}

#[tokio::test]
async fn cannot_complete_cancelled_order() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let stocks = [Stock::restore(product_id, 10, 5).unwrap()];
    let order = seed_pending_order(&mut database, &items, &stocks).await;
    let order_id = *order.id();
    persist_order_state(&mut database, order.cancel()).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::OrderNotConfirmedOrNotFound(order_id))
    );

    assert_order::<Cancelled>(&mut database, order_id, &items, Money::new(500)).await;
    assert_stock(&mut database, product_id, 10, 5).await;
}

#[tokio::test]
async fn cannot_complete_order_twice() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    let stocks = [Stock::restore(product_id, 10, 12).unwrap()];
    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    complete_order_use_case
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();

    assert_order::<Completed>(&mut database, order_id, &items, Money::new(500)).await;
    assert_stock(&mut database, product_id, 10, 7).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::OrderNotConfirmedOrNotFound(order_id))
    );

    assert_order::<Completed>(&mut database, order_id, &items, Money::new(500)).await;
    assert_stock(&mut database, product_id, 10, 7).await;
}

#[tokio::test]
async fn complete_order_without_stock_fails() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];
    let order_id = seed_confirmed_order(&mut database, &items, &[]).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::StockNotFound(product_id))
    );

    assert_order::<Confirmed>(&mut database, order_id, &items, Money::new(500)).await;

    let mut transaction = database.begin().await.unwrap();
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
async fn complete_order_with_insufficient_reserved_fails() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let items = vec![OrderItem::new(product_id, 5, Money::new(100)).unwrap()];

    let stocks = [Stock::restore(product_id, 10, 3).unwrap()];
    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::Stock(
            product_id,
            StockError::InsufficientReserved
        ))
    );

    assert_order::<Confirmed>(&mut database, order_id, &items, Money::new(500)).await;
    assert_stock(&mut database, product_id, 10, 3).await;
}

#[tokio::test]
async fn failed_completion_rolls_back_all_changes() {
    let mut database = InMemoryDatabase::new();
    let product_id_1 = ProductId::from_uuid(Uuid::from_u128(1));
    let product_id_2 = ProductId::from_uuid(Uuid::from_u128(2));

    let items = vec![
        OrderItem::new(product_id_1, 5, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 4, Money::new(200)).unwrap(),
    ];

    let stocks = [
        Stock::restore(product_id_1, 10, 7).unwrap(),
        Stock::restore(product_id_2, 10, 2).unwrap(),
    ];

    let order_id = seed_confirmed_order(&mut database, &items, &stocks).await;

    let mut complete_order_use_case = CompleteOrderUseCase::new(&mut database);
    assert_eq!(
        complete_order_use_case
            .execute(CompleteOrderCommand { order_id })
            .await,
        Err(CompleteOrderError::Stock(
            product_id_2,
            StockError::InsufficientReserved
        ))
    );

    assert_order::<Confirmed>(&mut database, order_id, &items, Money::new(1300)).await;
    assert_stock(&mut database, product_id_1, 10, 7).await;
    assert_stock(&mut database, product_id_2, 10, 2).await;

    let mut transaction = database.begin().await.unwrap();
    assert!(
        transaction
            .orders()
            .find_by_id::<Completed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    transaction.rollback().await.unwrap();
}
