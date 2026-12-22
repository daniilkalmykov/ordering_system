pub mod common;

use common::{FaultController, FaultPoint, FaultProductRepository};

use ordering_system::{
    InMemoryProductRepository, Money, Product, ProductId, ProductReader, ProductRepository,
    RepositoryError,
};

fn setup() -> (FaultProductRepository, FaultController) {
    let controller = FaultController::new();
    let repository =
        FaultProductRepository::new(InMemoryProductRepository::new(), controller.clone());

    (repository, controller)
}

#[tokio::test]
async fn works_without_faults() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product", Money::new(100));

    repository.insert(product.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(product.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![product.clone()]));

    let mut updated_product = product;
    updated_product.deactivate();
    repository.update(updated_product.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(updated_product.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![updated_product]));
}

#[tokio::test]
async fn find_by_id_returns_storage_failure() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product", Money::new(100));

    repository.insert(product.clone()).await.unwrap();
    controller.fail_on(FaultPoint::ProductFindById, 1);

    assert_eq!(
        repository.find_by_id(product_id).await,
        Err(RepositoryError::StorageFailure)
    );

    // The fault is one-shot; the next read must succeed.
    assert_eq!(repository.find_by_id(product_id).await, Ok(Some(product)));
}

#[tokio::test]
async fn find_all_returns_storage_failure() {
    let (mut repository, controller) = setup();
    let first = Product::new(ProductId::new(), "First", Money::new(100));
    let second = Product::new(ProductId::new(), "Second", Money::new(200));

    repository.insert(first.clone()).await.unwrap();
    repository.insert(second.clone()).await.unwrap();
    controller.fail_on(FaultPoint::ProductFindAll, 1);

    assert_eq!(
        repository.find_all().await,
        Err(RepositoryError::StorageFailure)
    );

    // HashMap iteration order is not guaranteed.
    let products = repository.find_all().await.unwrap();
    assert_eq!(products.len(), 2);
    assert!(products.contains(&first));
    assert!(products.contains(&second));
}

#[tokio::test]
async fn insert_failure_does_not_insert_product() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product", Money::new(100));
    controller.fail_on(FaultPoint::ProductInsert, 1);

    assert_eq!(
        repository.insert(product.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(repository.find_by_id(product_id).await, Ok(None));
    assert_eq!(repository.find_all().await, Ok(vec![]));

    repository.insert(product.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(product.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![product]));
}

#[tokio::test]
async fn update_failure_preserves_previous_product() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let original = Product::new(product_id, "Original", Money::new(100));
    repository.insert(original.clone()).await.unwrap();

    let mut updated_product = Product::new(product_id, "Updated", Money::new(200));
    updated_product.deactivate();
    controller.fail_on(FaultPoint::ProductUpdate, 1);

    assert_eq!(
        repository.update(updated_product).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(original.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![original]));
}

#[tokio::test]
async fn second_update_fails() {
    let (mut repository, controller) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "Original", Money::new(100));
    repository.insert(product).await.unwrap();

    let first_update = Product::new(product_id, "First update", Money::new(200));
    let mut second_update = Product::new(product_id, "Second update", Money::new(300));
    second_update.deactivate();
    controller.fail_on(FaultPoint::ProductUpdate, 2);

    repository.update(first_update.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(first_update.clone()))
    );
    assert_eq!(controller.call_count(FaultPoint::ProductUpdate), 1);

    assert_eq!(
        repository.update(second_update.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(first_update.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![first_update]));
    assert_eq!(controller.call_count(FaultPoint::ProductUpdate), 2);

    repository.update(second_update.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(second_update.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![second_update]));
    assert_eq!(controller.call_count(FaultPoint::ProductUpdate), 3);
}

#[tokio::test]
async fn duplicate_insert_preserves_original_error() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let original = Product::new(product_id, "Original", Money::new(100));
    let duplicate = Product::new(product_id, "Duplicate", Money::new(200));
    repository.insert(original.clone()).await.unwrap();

    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repository.find_by_id(product_id).await,
        Ok(Some(original.clone()))
    );
    assert_eq!(repository.find_all().await, Ok(vec![original]));
}

#[tokio::test]
async fn missing_product_update_preserves_original_error() {
    let (mut repository, _) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product", Money::new(100));

    assert_eq!(
        repository.update(product).await,
        Err(RepositoryError::NotFound)
    );
    assert_eq!(repository.find_by_id(product_id).await, Ok(None));
    assert_eq!(repository.find_all().await, Ok(vec![]));
}
