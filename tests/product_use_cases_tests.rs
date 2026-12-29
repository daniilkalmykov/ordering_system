use ordering_system::{
    CreateProductCommand, CreateProductError, CreateProductUseCase, GetProductUseCase,
    InMemoryDatabase, ListProductsUseCase, Money, ReadDatabase,
};

#[tokio::test]
async fn create_product_and_read_through_use_cases() {
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(19),
        })
        .await
        .unwrap();

    let get_product_use_case = GetProductUseCase::new(database.product_reader());

    let product = get_product_use_case
        .execute(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product 1");
    assert_eq!(product.price(), &Money::new(19));
    assert!(product.is_active());

    let list_products_use_case = ListProductsUseCase::new(database.product_reader());

    let products = list_products_use_case.execute().await.unwrap();

    assert_eq!(products.len(), 1);
    assert_eq!(products, vec![product]);
}

#[tokio::test]
async fn create_product_rejects_null_character() {
    let mut database = InMemoryDatabase::new();

    let result = CreateProductUseCase::new(&mut database)
        .execute(CreateProductCommand {
            name: "Cof\0fee".to_owned(),
            price: Money::new(250),
        })
        .await;

    assert_eq!(result, Err(CreateProductError::InvalidProductName));
}
