use ordering_system::{
    Cancelled, CompleteOrderCommand, CompleteOrderUseCase, Completed, ConfirmOrderCommand,
    ConfirmOrderUseCase, Confirmed, CreateOrderCommand, CreateOrderError, CreateOrderItemCommand,
    CreateOrderUseCase, CreateProductCommand, CreateProductUseCase, CreateStockCommand,
    CreateStockUseCase, Database, GetStockUseCase, InMemoryDatabase, Money, Order, OrderError,
    OrderItem, OrderReader, Pending, Product, ProductId, ProductReader, ProductRepository,
    ReadDatabase, Stock, UnitOfWork,
};

#[tokio::test]
async fn create_order_with_single_item() {
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let order = database
        .order_reader()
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
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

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

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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

    let order = database
        .order_reader()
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
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let _order: Order<Pending> = database
        .order_reader()
        .find_by_id(order_id)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn order_preserves_price_snapshot() {
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let mut transaction = database.begin().await.unwrap();

    transaction
        .products()
        .update(Product::new(product_id, "Product 1", Money::new(100)))
        .await
        .unwrap();

    let order = transaction
        .orders()
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(order.id(), &order_id);
    assert_eq!(order.total_price(), Money::new(10));
    assert_eq!(order.items().len(), 1);

    transaction.commit().await.unwrap();

    let item = &order.items()[0];

    assert_eq!(item.unit_price(), Money::new(10));

    assert_eq!(
        database
            .product_reader()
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
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);

    let product_id = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(10),
        })
        .await
        .unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

    let order_id = create_order_use_case
        .execute(CreateOrderCommand {
            items: vec![CreateOrderItemCommand {
                product_id,
                quantity: 1,
            }],
        })
        .await
        .unwrap();

    let order = database
        .order_reader()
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
    let mut database = InMemoryDatabase::new();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();

    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();
    let mut product = Product::new(product_id, "Product 1", Money::new(10));

    product.deactivate();
    transaction.products().insert(product).await.unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product 1", Money::new(10)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id, "Product 1", Money::new(u64::MAX)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    transaction
        .products()
        .insert(Product::new(
            product_id_1,
            "Product 1",
            Money::new(u64::MAX),
        ))
        .await
        .unwrap();

    transaction
        .products()
        .insert(Product::new(product_id_2, "Product 2", Money::new(100)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let product_id_1 = ProductId::new();
    let product_id_2 = ProductId::new();

    transaction
        .products()
        .insert(Product::new(product_id_1, "Product 1", Money::new(10)))
        .await
        .unwrap();

    transaction.commit().await.unwrap();

    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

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

#[tokio::test]
async fn full_order_lifecycle() {
    let mut database = InMemoryDatabase::new();

    let mut create_product_use_case = CreateProductUseCase::new(&mut database);
    let product_id_1 = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 1"),
            price: Money::new(100),
        })
        .await
        .unwrap();
    let product_id_2 = create_product_use_case
        .execute(CreateProductCommand {
            name: String::from("Product 2"),
            price: Money::new(250),
        })
        .await
        .unwrap();

    let mut create_stock_use_case = CreateStockUseCase::new(&mut database);
    for (product_id, initial_quantity) in [(product_id_1, 10), (product_id_2, 20)] {
        create_stock_use_case
            .execute(CreateStockCommand {
                product_id,
                initial_quantity,
            })
            .await
            .unwrap();
    }

    let order_id = CreateOrderUseCase::new(&mut database)
        .execute(CreateOrderCommand {
            items: vec![
                CreateOrderItemCommand {
                    product_id: product_id_1,
                    quantity: 3,
                },
                CreateOrderItemCommand {
                    product_id: product_id_2,
                    quantity: 2,
                },
            ],
        })
        .await
        .unwrap();

    let expected_items = vec![
        OrderItem::new(product_id_1, 3, Money::new(100)).unwrap(),
        OrderItem::new(product_id_2, 2, Money::new(250)).unwrap(),
    ];
    let expected_total = Money::new(800);

    let pending_order = database
        .order_reader()
        .find_by_id::<Pending>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(pending_order.id(), &order_id);
    assert_eq!(pending_order.items(), expected_items.as_slice());
    assert_eq!(pending_order.total_price(), expected_total);
    assert!(
        database
            .order_reader()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Completed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );

    let get_stock_use_case = GetStockUseCase::new(database.stock_reader());
    for (product_id, available, reserved) in [(product_id_1, 10, 0), (product_id_2, 20, 0)] {
        assert_eq!(
            get_stock_use_case.execute(product_id).await.unwrap(),
            Some(Stock::restore(product_id, available, reserved).unwrap())
        );
    }

    ConfirmOrderUseCase::new(&mut database)
        .execute(ConfirmOrderCommand { order_id })
        .await
        .unwrap();

    let confirmed_order = database
        .order_reader()
        .find_by_id::<Confirmed>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(confirmed_order.id(), &order_id);
    assert_eq!(confirmed_order.items(), expected_items.as_slice());
    assert_eq!(confirmed_order.total_price(), expected_total);
    assert!(
        database
            .order_reader()
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Completed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );

    let get_stock_use_case = GetStockUseCase::new(database.stock_reader());
    for (product_id, available, reserved) in [(product_id_1, 7, 3), (product_id_2, 18, 2)] {
        assert_eq!(
            get_stock_use_case.execute(product_id).await.unwrap(),
            Some(Stock::restore(product_id, available, reserved).unwrap())
        );
    }

    CompleteOrderUseCase::new(&mut database)
        .execute(CompleteOrderCommand { order_id })
        .await
        .unwrap();

    let completed_order = database
        .order_reader()
        .find_by_id::<Completed>(order_id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(completed_order.id(), &order_id);
    assert_eq!(completed_order.items(), expected_items.as_slice());
    assert_eq!(completed_order.total_price(), expected_total);
    assert!(
        database
            .order_reader()
            .find_by_id::<Pending>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Confirmed>(order_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .order_reader()
            .find_by_id::<Cancelled>(order_id)
            .await
            .unwrap()
            .is_none()
    );

    let get_stock_use_case = GetStockUseCase::new(database.stock_reader());
    for (product_id, available, reserved) in [(product_id_1, 7, 0), (product_id_2, 18, 0)] {
        assert_eq!(
            get_stock_use_case.execute(product_id).await.unwrap(),
            Some(Stock::restore(product_id, available, reserved).unwrap())
        );
    }
}
