pub mod common;

use common::{FaultController, FaultPoint, FaultStockRepository};
use ordering_system::{
    InMemoryStockRepository, ProductId, RepositoryError, Stock, StockReader, StockRepository,
};

fn setup() -> (FaultStockRepository, FaultController) {
    let controller = FaultController::new();
    let repository = FaultStockRepository::new(InMemoryStockRepository::new(), controller.clone());

    (repository, controller)
}

#[tokio::test]
async fn works_without_faults() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);

    repository.insert(stock.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(stock.clone()))
    );

    let mut updated_stock = stock;
    updated_stock.reserve(3).unwrap();
    repository.update(updated_stock.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(updated_stock))
    );
}

#[tokio::test]
async fn find_returns_storage_failure() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);

    repository.insert(stock.clone()).await.unwrap();
    controller.fail_on(FaultPoint::StockFindByProductId, 1);

    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Err(RepositoryError::StorageFailure)
    );

    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(stock))
    );
}

#[tokio::test]
async fn insert_failure_does_not_insert_stock() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    controller.fail_on(FaultPoint::StockInsert, 1);

    assert_eq!(
        repository.insert(stock.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(repository.find_by_product_id(product_id).await, Ok(None));

    repository.insert(stock.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(stock))
    );
}

#[tokio::test]
async fn update_failure_preserves_previous_stock() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let original = Stock::restore(product_id, 10, 2).unwrap();
    repository.insert(original.clone()).await.unwrap();

    let mut updated_stock = original.clone();
    updated_stock.reserve(3).unwrap();
    controller.fail_on(FaultPoint::StockUpdate, 1);

    assert_eq!(
        repository.update(updated_stock).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(original))
    );
}

#[tokio::test]
async fn second_update_fails() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);
    repository.insert(stock.clone()).await.unwrap();

    let mut first_update = stock;
    first_update.reserve(2).unwrap();
    let mut second_update = first_update.clone();
    second_update.reserve(3).unwrap();
    controller.fail_on(FaultPoint::StockUpdate, 2);

    repository.update(first_update.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(first_update.clone()))
    );
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 1);

    assert_eq!(
        repository.update(second_update.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(first_update))
    );
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 2);

    repository.update(second_update.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(second_update))
    );
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 3);
}

#[tokio::test]
async fn duplicate_insert_preserves_original_error() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let original = Stock::new(product_id, 10);
    let duplicate = Stock::restore(product_id, 25, 5).unwrap();
    repository.insert(original.clone()).await.unwrap();

    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repository.find_by_product_id(product_id).await,
        Ok(Some(original))
    );
}

#[tokio::test]
async fn missing_stock_update_preserves_original_error() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let stock = Stock::new(product_id, 10);

    assert_eq!(
        repository.update(stock).await,
        Err(RepositoryError::NotFound)
    );
    assert_eq!(repository.find_by_product_id(product_id).await, Ok(None));
}
