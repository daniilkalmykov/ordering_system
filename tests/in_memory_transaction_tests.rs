use ordering_system::{
    Confirmed, CreationKeyClaim, Database, IdempotencyKey, InMemoryDatabase, Money, Order,
    OrderCreationKeys, OrderId, OrderItem, OrderReader, OrderRepository, Pending, Product,
    ProductId, ProductReader, ProductRepository, ReadDatabase, RepositoryError, Stock, StockError,
    StockReader, StockRepository, TransactionError, UnitOfWork,
};
use uuid::Uuid;

async fn failing_operation(
    database: &mut InMemoryDatabase,
    product_id: ProductId,
) -> Result<(), RepositoryError> {
    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await?;

    transaction
        .products()
        .insert(Product::new(product_id, "Product B", Money::new(200)))
        .await?;

    Ok(())
}

#[tokio::test]
async fn commit_persists_product() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn commit_persists_stock() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn commit_persists_order() {
    let mut database = InMemoryDatabase::new();

    let mut transaction = database.begin().await.unwrap();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    transaction.orders().insert(order).await.unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(Ok(order), Order::<Pending>::new(order_id, order_items));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn commit_persists_multiple_repositories() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    let mut transaction = database.begin().await.unwrap();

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

    transaction.orders().insert(order).await.unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    let order = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(Ok(order), Order::<Pending>::new(order_id, order_items));

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn commit_persists_updates() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .update(Product::new(product_id, "Product B", Money::new(5)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product B");
    assert_eq!(product.price(), &Money::new(5));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_discards_product() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_discards_stock() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.stocks().find_by_product_id(product_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_discards_order() {
    let mut database = InMemoryDatabase::new();

    let mut transaction = database.begin().await.unwrap();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    transaction.orders().insert(order).await.unwrap();
    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.orders().find_by_id::<Pending>(order_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_preserves_existing_data() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .update(Product::new(product_id, "Product B", Money::new(5)))
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_discards_multiple_repository_changes() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    let mut transaction = database.begin().await.unwrap();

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

    transaction.orders().insert(order).await.unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    let order = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(
        Ok(order),
        Order::<Pending>::new(order_id, order_items.clone())
    );

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id);

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .update(Product::new(product_id, "Product B", Money::new(5)))
        .await
        .unwrap();

    transaction
        .stocks()
        .update(Stock::new(product_id, 100))
        .await
        .unwrap();

    transaction
        .orders()
        .update(
            Order::new(
                order_id,
                vec![OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap()],
            )
            .unwrap(),
        )
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    let order = transaction
        .orders()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(Ok(order), Order::<Pending>::new(order_id, order_items));

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id);
}

#[tokio::test]
async fn drop_discards_uncommitted_changes() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    drop(transaction);

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn failed_transaction_preserves_all_stocks() {
    let mut database = InMemoryDatabase::new();

    let product_id_1 = ProductId::from_uuid(Uuid::from_u128(1));
    let product_id_2 = ProductId::from_uuid(Uuid::from_u128(2));

    let mut transaction = database.begin().await.unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id_1, 10))
        .await
        .unwrap();

    transaction
        .stocks()
        .insert(Stock::new(product_id_2, 2))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let mut stock = transaction
        .stocks()
        .find_by_product_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    stock.reserve(5).unwrap();

    transaction.stocks().update(stock).await.unwrap();

    let mut stock = transaction
        .stocks()
        .find_by_product_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.reserve(5), Err(StockError::InsufficientStock));

    transaction.stocks().update(stock).await.unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id_1);

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 2);
    assert_eq!(stock.reserved(), 0);
    assert_eq!(stock.product_id(), &product_id_2);

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn early_return_discards_changes() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();

    let result = failing_operation(&mut database, product_id).await;

    assert_eq!(result, Err(RepositoryError::AlreadyExists));

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id).await
    );
}

#[tokio::test]
async fn rollback_preserves_order_state() {
    let mut database = InMemoryDatabase::new();

    let mut transaction = database.begin().await.unwrap();

    let order_id = OrderId::new();
    let order_items = vec![
        OrderItem::new(ProductId::new(), 1, Money::new(1)).unwrap(),
        OrderItem::new(ProductId::new(), 2, Money::new(2)).unwrap(),
        OrderItem::new(ProductId::new(), 3, Money::new(3)).unwrap(),
    ];

    let order = Order::new(order_id, order_items.clone()).unwrap();

    transaction.orders().insert(order).await.unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order = transaction
        .orders()
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    transaction.orders().update(order.confirm()).await.unwrap();

    assert!(
        transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap()
            .is_some()
    );

    assert!(
        transaction
            .orders()
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .is_none()
    );

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let order = transaction
        .orders()
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.items(), &order_items);
    assert_eq!(Ok(order), Order::<Pending>::new(order_id, order_items));
    assert_eq!(
        Ok(None),
        transaction.orders().find_by_id::<Confirmed>(order_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn transaction_reads_its_own_writes() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product A", Money::new(100)))
        .await
        .unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id).await
    );

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn transaction_reads_previous_commit() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_1);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product B", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_1);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    let product = transaction
        .products()
        .find_by_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_2);
    assert_eq!(product.name(), "Product B");
    assert_eq!(product.price(), &Money::new(100));

    assert_eq!(2, transaction.products().find_all().await.unwrap().len());

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn rollback_does_not_affect_previous_commit() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_1);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product B", Money::new(100)))
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id_1)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_1);
    assert_eq!(product.name(), "Product A");
    assert_eq!(product.price(), &Money::new(100));

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id_2).await
    );

    assert_eq!(1, transaction.products().find_all().await.unwrap().len());

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn database_is_reusable_after_rollback() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product A", Money::new(100)))
        .await
        .unwrap();

    transaction.rollback().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        Ok(None),
        transaction.products().find_by_id(product_id_1).await
    );

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product B", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    let product = transaction
        .products()
        .find_by_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id_2);
    assert_eq!(product.name(), "Product B");
    assert_eq!(product.price(), &Money::new(100));

    assert_eq!(1, transaction.products().find_all().await.unwrap().len());

    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn read_product_after_transaction_rollback() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let uncommitted_product_id = ProductId::new();
    let original_product = Product::new(product_id, "Product A", Money::new(100));

    let mut transaction = database.begin().await.unwrap();
    transaction
        .products()
        .insert(original_product.clone())
        .await
        .unwrap();
    transaction.commit().await.unwrap();

    assert_eq!(
        database
            .product_reader()
            .find_by_id(product_id)
            .await
            .unwrap(),
        Some(original_product.clone())
    );

    let mut transaction = database.begin().await.unwrap();
    let mut updated_product = transaction
        .products()
        .find_by_id(product_id)
        .await
        .unwrap()
        .unwrap();

    updated_product.deactivate();
    transaction
        .products()
        .update(updated_product.clone())
        .await
        .unwrap();
    let uncommitted_product = Product::new(uncommitted_product_id, "Product B", Money::new(200));
    transaction
        .products()
        .insert(uncommitted_product.clone())
        .await
        .unwrap();

    assert_eq!(
        transaction.products().find_by_id(product_id).await.unwrap(),
        Some(updated_product)
    );
    assert_eq!(
        transaction
            .products()
            .find_by_id(uncommitted_product_id)
            .await
            .unwrap(),
        Some(uncommitted_product)
    );

    transaction.rollback().await.unwrap();

    let reader = database.product_reader();

    assert_eq!(
        reader.find_by_id(product_id).await.unwrap(),
        Some(original_product.clone())
    );
    assert_eq!(
        reader.find_by_id(uncommitted_product_id).await.unwrap(),
        None
    );
    assert_eq!(reader.find_all().await.unwrap(), vec![original_product]);
}

#[tokio::test]
async fn read_stock_after_transaction_rollback() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let uncommitted_stock_id = ProductId::new();
    let original_stock = Stock::restore(product_id, 10, 2).unwrap();

    let mut transaction = database.begin().await.unwrap();
    transaction
        .stocks()
        .insert(original_stock.clone())
        .await
        .unwrap();
    transaction.commit().await.unwrap();

    assert_eq!(
        database
            .stock_reader()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        Some(original_stock.clone())
    );

    let mut transaction = database.begin().await.unwrap();
    let mut updated_stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    updated_stock.reserve(4).unwrap();
    transaction.stocks().update(updated_stock).await.unwrap();
    let uncommitted_stock = Stock::new(uncommitted_stock_id, 20);
    transaction
        .stocks()
        .insert(uncommitted_stock.clone())
        .await
        .unwrap();

    let stock = transaction
        .stocks()
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.available(), 6);
    assert_eq!(stock.reserved(), 6);
    assert_eq!(
        transaction
            .stocks()
            .find_by_product_id(uncommitted_stock_id)
            .await
            .unwrap(),
        Some(uncommitted_stock)
    );

    transaction.rollback().await.unwrap();

    let reader = database.stock_reader();
    assert_eq!(
        reader.find_by_product_id(product_id).await.unwrap(),
        Some(original_stock)
    );
    assert_eq!(
        reader
            .find_by_product_id(uncommitted_stock_id)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn commit_fails_when_creation_key_has_no_order() {
    let mut database = InMemoryDatabase::new();
    let key = IdempotencyKey::new("missing-order".to_owned()).unwrap();
    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .claim_creation_key(&key, &[(ProductId::new(), 1)], OrderId::new())
            .await,
        Ok(CreationKeyClaim::Claimed)
    );

    assert_eq!(
        transaction.commit().await,
        Err(TransactionError::CommitFailed)
    );
}

#[tokio::test]
async fn failed_commit_discards_all_changes() {
    let mut database = InMemoryDatabase::new();
    let product_id = ProductId::new();
    let key = IdempotencyKey::new("discard-changes".to_owned()).unwrap();
    let mut transaction = database.begin().await.unwrap();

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
    assert_eq!(
        transaction
            .orders()
            .claim_creation_key(&key, &[(product_id, 2)], OrderId::new())
            .await,
        Ok(CreationKeyClaim::Claimed)
    );

    assert_eq!(
        transaction.commit().await,
        Err(TransactionError::CommitFailed)
    );
    assert_eq!(
        database
            .product_reader()
            .find_by_id(product_id)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        database
            .stock_reader()
            .find_by_product_id(product_id)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn failed_commit_releases_creation_key() {
    let mut database = InMemoryDatabase::new();
    let key = IdempotencyKey::new("retry-after-failure".to_owned()).unwrap();
    let items = [(ProductId::new(), 2)];
    let mut transaction = database.begin().await.unwrap();

    assert_eq!(
        transaction
            .orders()
            .claim_creation_key(&key, &items, OrderId::new())
            .await,
        Ok(CreationKeyClaim::Claimed)
    );
    assert_eq!(
        transaction.commit().await,
        Err(TransactionError::CommitFailed)
    );

    let mut retry = database.begin().await.unwrap();
    assert_eq!(
        retry
            .orders()
            .claim_creation_key(&key, &items, OrderId::new())
            .await,
        Ok(CreationKeyClaim::Claimed)
    );
    retry.rollback().await.unwrap();
}
