use ordering_system::{
    InMemoryStockRepository, ProductId, RepositoryError, Stock, StockReader, StockRepository,
};

#[tokio::test]
async fn insert_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    let stock = Stock::new(ProductId::new(), 10);

    assert_eq!(Ok(()), stock_repository.insert(stock).await);
}

#[tokio::test]
async fn find_stock_by_product_id() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);

    assert_eq!(Ok(()), stock_repository.insert(stock.clone()).await);
    assert_eq!(
        Ok(Some(stock)),
        stock_repository.find_by_product_id(product_id).await
    );
}

#[tokio::test]
async fn find_nonexistent_stock() {
    let stock_repository = InMemoryStockRepository::new();

    assert_eq!(
        Ok(None),
        stock_repository.find_by_product_id(ProductId::new()).await
    );
}

#[tokio::test]
async fn duplicate_stock_rejected() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    let stock_2 = Stock::restore(product_id, 20, 5).unwrap();

    assert_eq!(Ok(()), stock_repository.insert(stock).await);
    assert_eq!(
        Err(RepositoryError::AlreadyExists),
        stock_repository.insert(stock_2).await
    );
}

#[tokio::test]
async fn duplicate_insert_preserves_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    let stock_2 = Stock::restore(product_id, 20, 5).unwrap();

    assert_eq!(Ok(()), stock_repository.insert(stock).await);
    assert_eq!(
        Err(RepositoryError::AlreadyExists),
        stock_repository.insert(stock_2).await
    );

    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .reserved(),
        0
    );
    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .available(),
        10
    );
}

#[tokio::test]
async fn update_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    let updated_stock = Stock::restore(product_id, 7, 3).unwrap();

    assert_eq!(Ok(()), stock_repository.insert(stock).await);
    assert_eq!(Ok(()), stock_repository.update(updated_stock).await);

    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .reserved(),
        3
    );
    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .available(),
        7
    );
}

#[tokio::test]
async fn update_nonexistent_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    assert_eq!(
        Err(RepositoryError::NotFound),
        stock_repository
            .update(Stock::new(ProductId::new(), 15))
            .await
    );
}

#[tokio::test]
async fn failed_update_preserves_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    let missing_id = ProductId::new();
    let updated_stock = Stock::restore(missing_id, 7, 3).unwrap();

    assert_eq!(Ok(()), stock_repository.insert(stock).await);
    assert_eq!(
        Err(RepositoryError::NotFound),
        stock_repository.update(updated_stock).await
    );

    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .reserved(),
        0
    );
    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .available(),
        10
    );

    assert_eq!(
        Ok(None),
        stock_repository.find_by_product_id(missing_id).await
    );
}

#[tokio::test]
async fn read_returns_independent_stock() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();

    assert_eq!(
        Ok(()),
        stock_repository.insert(Stock::new(product_id, 10)).await
    );

    let mut stock = stock_repository
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    stock.reserve(5).unwrap();

    assert_eq!(stock.reserved(), 5);
    assert_eq!(stock.available(), 5);

    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .reserved(),
        0
    );
    assert_eq!(
        stock_repository
            .find_by_product_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .available(),
        10
    );
}

#[tokio::test]
async fn multiple_stocks_are_independent() {
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();
    let product_id_2 = ProductId::new();

    assert_eq!(
        Ok(()),
        stock_repository.insert(Stock::new(product_id, 10)).await
    );

    assert_eq!(
        Ok(()),
        stock_repository.insert(Stock::new(product_id_2, 10)).await
    );

    let mut stock = stock_repository
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    stock.reserve(5).unwrap();

    assert_eq!(Ok(()), stock_repository.update(stock).await);

    let stock = stock_repository
        .find_by_product_id(product_id)
        .await
        .unwrap()
        .unwrap();

    let stock_2 = stock_repository
        .find_by_product_id(product_id_2)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.reserved(), 5);
    assert_eq!(stock.available(), 5);

    assert_eq!(stock_2.reserved(), 0);
    assert_eq!(stock_2.available(), 10);
}
