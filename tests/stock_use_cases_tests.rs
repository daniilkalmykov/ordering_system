use ordering_system::{
    CreateProductCommand, CreateProductUseCase, CreateStockCommand, CreateStockError,
    CreateStockUseCase, GetStockUseCase, InMemoryProductRepository, InMemoryStockRepository, Money,
    ProductId, RepositoryError,
};

#[tokio::test]
async fn create_stock_for_existing_product() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut stock_repository = InMemoryStockRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_stock_use_case =
        CreateStockUseCase::new(&mut stock_repository, &product_repository);

    create_stock_use_case
        .execute(CreateStockCommand {
            product_id,
            initial_quantity: 10,
        })
        .await
        .unwrap();

    let get_stock_use_case = GetStockUseCase::new(&stock_repository);

    let stock = get_stock_use_case
        .execute(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
}

#[tokio::test]
async fn create_stock_for_nonexistent_product() {
    let product_repository = InMemoryProductRepository::new();
    let mut stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();

    let mut create_stock_use_case =
        CreateStockUseCase::new(&mut stock_repository, &product_repository);

    assert_eq!(
        create_stock_use_case
            .execute(CreateStockCommand {
                product_id,
                initial_quantity: 10,
            })
            .await,
        Err(CreateStockError::ProductNotFound(product_id))
    );

    let get_stock_use_case = GetStockUseCase::new(&stock_repository);

    assert_eq!(None, get_stock_use_case.execute(product_id).await.unwrap())
}

#[tokio::test]
async fn create_stock_with_zero_quantity() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut stock_repository = InMemoryStockRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_stock_use_case =
        CreateStockUseCase::new(&mut stock_repository, &product_repository);

    create_stock_use_case
        .execute(CreateStockCommand {
            product_id,
            initial_quantity: 0,
        })
        .await
        .unwrap();

    let get_stock_use_case = GetStockUseCase::new(&stock_repository);

    let stock = get_stock_use_case
        .execute(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.available(), 0);
    assert_eq!(stock.reserved(), 0);
}

#[tokio::test]
async fn duplicate_stock_creation_rejected() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut stock_repository = InMemoryStockRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_stock_use_case =
        CreateStockUseCase::new(&mut stock_repository, &product_repository);

    create_stock_use_case
        .execute(CreateStockCommand {
            product_id,
            initial_quantity: 10,
        })
        .await
        .unwrap();

    assert_eq!(
        Err(CreateStockError::Repository(RepositoryError::AlreadyExists)),
        create_stock_use_case
            .execute(CreateStockCommand {
                product_id,
                initial_quantity: 50,
            })
            .await
    );

    let get_stock_use_case = GetStockUseCase::new(&stock_repository);

    let stock = get_stock_use_case
        .execute(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stock.product_id(), &product_id);
    assert_eq!(stock.available(), 10);
    assert_eq!(stock.reserved(), 0);
}

#[tokio::test]
async fn get_nonexistent_stock() {
    let stock_repository = InMemoryStockRepository::new();

    let product_id = ProductId::new();

    let get_stock_use_case = GetStockUseCase::new(&stock_repository);

    assert_eq!(None, get_stock_use_case.execute(product_id).await.unwrap())
}
