use ordering_system::{
    CreateProductCommand, CreateProductUseCase, GetProductUseCase, InMemoryProductRepository,
    ListProductsUseCase, Money,
};

#[tokio::test]
async fn create_product_and_read_through_use_cases() {
    let mut repository = InMemoryProductRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(19),
        })
        .await
        .unwrap();

    let get_product_use_case = GetProductUseCase::new(&repository);

    let product = get_product_use_case
        .execute(product_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(product.id(), &product_id);
    assert_eq!(product.name(), "Product 1");
    assert_eq!(product.price(), &Money::new(19));
    assert!(product.is_active());

    let list_products_use_case = ListProductsUseCase::new(&repository);

    let products = list_products_use_case.execute().await.unwrap();

    assert_eq!(products.len(), 1);
    assert_eq!(products, vec![product]);
}
