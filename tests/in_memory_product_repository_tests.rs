use ordering_system::{
    InMemoryProductRepository, Money, Product, ProductId, ProductReader, ProductRepository,
    RepositoryError,
};

#[tokio::test]
async fn new_repository_is_empty() {
    let product_repository = InMemoryProductRepository::new();

    assert_eq!(Ok(vec![]), product_repository.find_all().await);
}

#[tokio::test]
async fn insert_product() {
    let mut product_repository = InMemoryProductRepository::new();

    let product = Product::new(ProductId::new(), "Product 1", Money::new(1));

    assert_eq!(Ok(()), product_repository.insert(product).await);
}

#[tokio::test]
async fn find_product_by_id() {
    let mut product_repository = InMemoryProductRepository::new();

    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product 1", Money::new(1));

    assert!(product_repository.insert(product.clone()).await.is_ok());

    assert_eq!(
        product_repository.find_by_id(product_id).await,
        Ok(Some(product))
    );
}

#[tokio::test]
async fn find_nonexistent_product() {
    let repository = InMemoryProductRepository::new();

    let result = repository.find_by_id(ProductId::new()).await.unwrap();

    assert!(result.is_none());
}

#[tokio::test]
async fn find_all_products() {
    let mut product_repository = InMemoryProductRepository::new();

    let product = Product::new(ProductId::new(), "Product 1", Money::new(1));
    let product_2 = Product::new(ProductId::new(), "Product 2", Money::new(2));

    assert!(product_repository.insert(product.clone()).await.is_ok());
    assert!(product_repository.insert(product_2.clone()).await.is_ok());

    let products = product_repository.find_all().await.unwrap();

    assert_eq!(products.len(), 2);
    assert!(products.contains(&product));
    assert!(products.contains(&product_2));
}

#[tokio::test]
async fn duplicate_insert_rejected() {
    let mut product_repository = InMemoryProductRepository::new();

    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product 1", Money::new(1));
    let product_2 = Product::new(product_id, "Product 2", Money::new(2));

    assert!(product_repository.insert(product).await.is_ok());

    assert_eq!(
        product_repository.insert(product_2).await,
        Err(RepositoryError::AlreadyExists)
    );
}

#[tokio::test]
async fn duplicate_insert_preserves_product() {
    let mut product_repository = InMemoryProductRepository::new();

    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product 1", Money::new(1));
    let product_2 = Product::new(product_id, "Product 2", Money::new(2));

    assert!(product_repository.insert(product.clone()).await.is_ok());

    assert_eq!(
        product_repository.insert(product_2).await,
        Err(RepositoryError::AlreadyExists)
    );

    assert_eq!(
        product_repository.find_by_id(product_id).await,
        Ok(Some(product))
    );
}

#[tokio::test]
async fn update_product() {
    let mut product_repository = InMemoryProductRepository::new();

    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product 1", Money::new(1));
    let updated_product = Product::new(product_id, "Product 1 New", Money::new(10));

    assert!(product_repository.insert(product).await.is_ok());
    assert!(
        product_repository
            .update(updated_product.clone())
            .await
            .is_ok()
    );

    assert_eq!(
        product_repository.find_by_id(product_id).await,
        Ok(Some(updated_product))
    );
}

#[tokio::test]
async fn update_nonexistent_product() {
    let mut product_repository = InMemoryProductRepository::new();
    let product = Product::new(ProductId::new(), "Product 1", Money::new(1));

    assert_eq!(
        product_repository.update(product).await,
        Err(RepositoryError::NotFound)
    );
}

#[tokio::test]
async fn failed_update_preserves_repository() {
    let mut product_repository = InMemoryProductRepository::new();

    let product_id = ProductId::new();
    let product = Product::new(product_id, "Product 1", Money::new(1));
    let failed_updated_product = Product::new(ProductId::new(), "Product 1 New", Money::new(10));

    assert!(product_repository.insert(product.clone()).await.is_ok());

    assert_eq!(
        product_repository.update(failed_updated_product).await,
        Err(RepositoryError::NotFound)
    );

    assert_eq!(
        Ok(vec![product.clone()]),
        product_repository.find_all().await
    );

    assert_eq!(
        product_repository.find_by_id(product_id).await,
        Ok(Some(product))
    );
}
