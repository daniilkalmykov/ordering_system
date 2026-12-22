pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    Cancelled, Completed, Confirmed, CreateStockCommand, CreateStockError, CreateStockUseCase,
    Database, Order, OrderId, OrderItem, OrderReader, OrderRepository, Pending, ProductRepository,
    ReadDatabase, RepositoryError, Stock, StockReader, StockRepository, TransactionError,
    UnitOfWork,
};
use support::{ExpectedCalls, Failure, assert_products, setup, two_products};

async fn assert_failure(failure: Failure, expected: ExpectedCalls) {
    let (mut db, controller) = setup();
    let products = two_products();
    let target_id = *products[0].id();
    let existing_id = *products[1].id();

    // Target product exists but has no stock. Seed unrelated records to verify
    // they survive both begin and commit failures.
    let existing_stock = Stock::new(existing_id, 10);
    let existing_order = Order::new(
        OrderId::new(),
        vec![OrderItem::new(existing_id, 2, *products[1].price()).unwrap()],
    )
    .unwrap();
    let order_id = *existing_order.id();

    let mut tx = db.begin().await.unwrap();
    for product in &products {
        tx.products().insert(product.clone()).await.unwrap();
    }
    tx.stocks().insert(existing_stock.clone()).await.unwrap();
    tx.orders().insert(existing_order.clone()).await.unwrap();
    tx.commit().await.unwrap();

    failure.inject(&controller);
    let result = CreateStockUseCase::new(&mut db)
        .execute(CreateStockCommand {
            product_id: target_id,
            initial_quantity: 10,
        })
        .await;

    let expected_error = match failure {
        Failure::Repository(_, _) => CreateStockError::Repository(RepositoryError::StorageFailure),
        Failure::Begin => CreateStockError::Transaction(TransactionError::BeginFailed),
        Failure::Commit => CreateStockError::Transaction(TransactionError::CommitFailed),
        Failure::CommitUnknownBeforeApply | Failure::CommitUnknownAfterApply => {
            CreateStockError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
    };
    assert_eq!(result, Err(expected_error));

    failure.assert_calls(&controller, expected);

    assert_products(&db, &products).await;
    assert_eq!(
        db.stock_reader().find_by_product_id(target_id).await,
        Ok(failure
            .persists_changes()
            .then(|| Stock::new(target_id, 10)))
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(existing_id).await,
        Ok(Some(existing_stock))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Pending>(order_id).await,
        Ok(Some(existing_order))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Confirmed>(order_id).await,
        Ok(None)
    );
    assert_eq!(
        db.order_reader().find_by_id::<Completed>(order_id).await,
        Ok(None)
    );
    assert_eq!(
        db.order_reader().find_by_id::<Cancelled>(order_id).await,
        Ok(None)
    );
}

#[tokio::test]
async fn product_find_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::ProductFindById, 1),
        ExpectedCalls {
            product_find: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn stock_insert_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::StockInsert, 1),
        ExpectedCalls {
            product_find: 1,
            stock_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn begin_failure() {
    assert_failure(Failure::Begin, ExpectedCalls::default()).await;
}

#[tokio::test]
async fn commit_failure() {
    assert_failure(
        Failure::Commit,
        ExpectedCalls {
            product_find: 1,
            stock_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn commit_unknown_before_apply() {
    assert_failure(
        Failure::CommitUnknownBeforeApply,
        ExpectedCalls {
            product_find: 1,
            stock_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn commit_unknown_after_apply() {
    assert_failure(
        Failure::CommitUnknownAfterApply,
        ExpectedCalls {
            product_find: 1,
            stock_insert: 1,
            ..Default::default()
        },
    )
    .await;
}
