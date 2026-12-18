mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    Cancelled, Completed, Confirmed, CreateOrderCommand, CreateOrderError, CreateOrderItemCommand,
    CreateOrderUseCase, Order, OrderItem, OrderReader, Pending, ReadDatabase, RepositoryError,
    TransactionError,
};
use support::{ExpectedCalls, Failure, InitialOrderState, OrderFixture, assert_order_absent, setup};

async fn assert_failure(failure: Failure, expected: ExpectedCalls) {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;

    let command = CreateOrderCommand {
        items: fixture
            .products
            .iter()
            .map(|product| CreateOrderItemCommand {
                product_id: *product.id(),
                quantity: 2,
            })
            .collect(),
    };

    failure.inject(&controller);
    let result = CreateOrderUseCase::new(&mut db).execute(command).await;

    let expected_error = match failure {
        Failure::Repository(_, _) => CreateOrderError::Repository(RepositoryError::StorageFailure),
        Failure::Begin => CreateOrderError::Transaction(TransactionError::BeginFailed),
        Failure::Commit => CreateOrderError::Transaction(TransactionError::CommitFailed),
        Failure::CommitUnknownBeforeApply | Failure::CommitUnknownAfterApply => {
            CreateOrderError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
    };
    assert_eq!(result, Err(expected_error));

    let expected_attempts = expected.order_insert;
    failure.assert_calls(&controller, expected);

    // The generated OrderId is not part of Err. The shared observer records
    // insert attempts even if insertion or transaction commit subsequently fails.
    let attempts = controller.order_insert_attempts();
    assert_eq!(attempts.len(), expected_attempts);

    fixture.assert_unchanged(&db).await;
    for order_id in attempts {
        assert_ne!(order_id, fixture.order_id());
        if failure.persists_changes() {
            let expected_order = Order::new(
                order_id,
                fixture
                    .products
                    .iter()
                    .map(|product| OrderItem::new(*product.id(), 2, *product.price()).unwrap())
                    .collect(),
            )
            .unwrap();

            let reader = db.order_reader();
            assert_eq!(
                reader.find_by_id::<Pending>(order_id).await,
                Ok(Some(expected_order))
            );
            assert_eq!(reader.find_by_id::<Confirmed>(order_id).await, Ok(None));
            assert_eq!(reader.find_by_id::<Completed>(order_id).await, Ok(None));
            assert_eq!(reader.find_by_id::<Cancelled>(order_id).await, Ok(None));
        } else {
            assert_order_absent(&db, order_id).await;
        }
    }
}

#[tokio::test]
async fn first_product_find_failure() {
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
async fn second_product_find_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::ProductFindById, 2),
        ExpectedCalls {
            product_find: 2,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn order_insert_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::OrderInsert, 1),
        ExpectedCalls {
            product_find: 2,
            order_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn begin_failure() {
    assert_failure(
        Failure::Begin,
        ExpectedCalls::default(),
    )
    .await;
}

#[tokio::test]
async fn commit_failure() {
    assert_failure(
        Failure::Commit,
        ExpectedCalls {
            product_find: 2,
            order_insert: 1,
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
            product_find: 2,
            order_insert: 1,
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
            product_find: 2,
            order_insert: 1,
            ..Default::default()
        },
    )
    .await;
}
