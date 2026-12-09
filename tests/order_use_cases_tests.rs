use ordering_system::{
    CreateOrderCommand, CreateOrderError, CreateOrderItemCommand, CreateOrderUseCase,
    CreateProductCommand, CreateProductUseCase, InMemoryOrderRepository, InMemoryProductRepository,
    Money, Order, OrderError, OrderReader, Pending, Product, ProductId, ProductReader,
    ProductRepository,
};

#[tokio::test]
async fn create_order_with_single_item() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let order = order_repository
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.total_price(), Money::new(10));
    assert_eq!(order.items().len(), 1);

    let item = &order.items()[0];

    assert_eq!(item.id(), &product_id);
    assert_eq!(item.quantity(), 1);
    assert_eq!(item.unit_price(), Money::new(10));
}

#[tokio::test]
async fn create_order_with_multiple_items() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id_1 = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let product_id_2 = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 2"),
            price: Money::new(100),
        })
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id_1,
                    quantity: 1,
                },
                CreateOrderItemCommand {
                    product_id: product_id_2,
                    quantity: 2,
                },
            ],
        })
        .await
        .unwrap();

    let order = order_repository
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.total_price(), Money::new(210));
    assert_eq!(order.items().len(), 2);

    let item = &order.items()[0];

    assert_eq!(item.id(), &product_id_1);
    assert_eq!(item.quantity(), 1);
    assert_eq!(item.unit_price(), Money::new(10));

    let item = &order.items()[1];

    assert_eq!(item.id(), &product_id_2);
    assert_eq!(item.quantity(), 2);
    assert_eq!(item.unit_price(), Money::new(100));
}

#[tokio::test]
async fn created_order_is_pending() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let _order: Order<Pending> = order_repository
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn order_preserves_price_snapshot() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    product_repository
        .update(Product::new(product_id, "Product 1", Money::new(100)))
        .await
        .unwrap();

    let order = order_repository
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.total_price(), Money::new(10));
    assert_eq!(order.items().len(), 1);

    let item = &order.items()[0];

    assert_eq!(item.unit_price(), Money::new(10));

    assert_eq!(
        product_repository
            .find_by_id(product_id)
            .await
            .unwrap()
            .unwrap()
            .price(),
        &Money::new(100)
    );
}

#[tokio::test]
async fn create_order_without_stock() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut product_repository);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let order = order_repository
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.total_price(), Money::new(10));
    assert_eq!(order.items().len(), 1);
}

#[tokio::test]
async fn create_order_with_nonexistent_product() {
    let product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let product_id = ProductId::new();
    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id,
                    quantity: 1,
                },
                CreateOrderItemCommand {
                    product_id: ProductId::new(),
                    quantity: 2,
                },
            ],
        })
        .await;

    assert_eq!(result, Err(CreateOrderError::ProductNotFound(product_id)))
}

#[tokio::test]
async fn create_order_with_inactive_product() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id = ProductId::new();
    let mut product = Product::new(product_id, "Product 1", Money::new(10));

    product.deactivate();
    product_repository.insert(product).await.unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id,
                    quantity: 1,
                },
                CreateOrderItemCommand {
                    product_id: ProductId::new(),
                    quantity: 2,
                },
            ],
        })
        .await;

    assert_eq!(result, Err(CreateOrderError::ProductInactive(product_id)))
}

#[tokio::test]
async fn create_order_with_zero_quantity() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id = ProductId::new();

    product_repository
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id: product_id,
                quantity: 0,
            }],
        })
        .await;

    assert_eq!(
        result,
        Err(CreateOrderError::Order(OrderError::ZeroQuantity))
    )
}

#[tokio::test]
async fn create_empty_order() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id = ProductId::new();

    product_repository
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand { items: vec![] })
        .await;

    assert_eq!(
        result,
        Err(CreateOrderError::Order(OrderError::ZeroItemsPicked))
    )
}

#[tokio::test]
async fn create_order_with_duplicate_products() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id = ProductId::new();

    product_repository
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id,
                    quantity: 10,
                },
                CreateOrderItemCommand {
                    product_id: product_id,
                    quantity: 2,
                },
            ],
        })
        .await;

    assert_eq!(
        result,
        Err(CreateOrderError::Order(OrderError::DuplicateItems))
    )
}

#[tokio::test]
async fn create_order_with_item_price_overflow() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id = ProductId::new();

    product_repository
        .insert(Product::new(product_id, "Product 1", Money::new(u64::MAX)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id: product_id,
                quantity: 2,
            }],
        })
        .await;

    assert_eq!(
        result,
        Err(CreateOrderError::Order(OrderError::MaxMoneyReached))
    )
}

#[tokio::test]
async fn create_order_with_total_price_overflow() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    product_repository
        .insert(Product::new(
            product_id_1,
            "Product 1",
            Money::new(u64::MAX),
        ))
        .await
        .unwrap();

    product_repository
        .insert(Product::new(product_id_2, "Product 2", Money::new(100)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id_1,
                    quantity: 1,
                },
                CreateOrderItemCommand {
                    product_id: product_id_2,
                    quantity: 1,
                },
            ],
        })
        .await;

    assert_eq!(
        result,
        Err(CreateOrderError::Order(OrderError::MaxMoneyReached))
    )
}

#[tokio::test]
async fn create_order_with_invalid_second_item() {
    let mut product_repository = InMemoryProductRepository::new();
    let mut order_repository = InMemoryOrderRepository::new();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    product_repository
        .insert(Product::new(product_id_1, "Product 1", Money::new(10)))
        .await
        .unwrap();

    let mut create_order_use_case =
        CreateOrderUseCase::new(&mut order_repository, &product_repository);

    let result = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id_1,
                    quantity: 1,
                },
                CreateOrderItemCommand {
                    product_id: product_id_2,
                    quantity: 1,
                },
            ],
        })
        .await;

    assert_eq!(result, Err(CreateOrderError::ProductNotFound(product_id_2)))
}
