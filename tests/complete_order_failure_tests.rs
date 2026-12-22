pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    CompleteOrderCommand, CompleteOrderError, CompleteOrderUseCase, RepositoryError,
    TransactionError,
};
use support::{
    CommittedOrderState, ExpectedCalls, Failure, InitialOrderState, OrderFixture, setup,
};

async fn assert_failure(failure: Failure, expected: ExpectedCalls) {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Confirmed).await;

    failure.inject(&controller);
    let result = CompleteOrderUseCase::new(&mut db)
        .execute(CompleteOrderCommand {
            order_id: fixture.order_id(),
        })
        .await;

    let expected_error = match failure {
        Failure::Repository(_, _) => {
            CompleteOrderError::Repository(RepositoryError::StorageFailure)
        }
        Failure::Begin => CompleteOrderError::Transaction(TransactionError::BeginFailed),
        Failure::Commit => CompleteOrderError::Transaction(TransactionError::CommitFailed),
        Failure::CommitUnknownBeforeApply | Failure::CommitUnknownAfterApply => {
            CompleteOrderError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
    };
    assert_eq!(result, Err(expected_error));

    failure.assert_calls(&controller, expected);
    if failure.persists_changes() {
        fixture
            .assert_committed(&db, CommittedOrderState::Completed)
            .await;
    } else {
        fixture.assert_unchanged(&db).await;
    }
}

#[tokio::test]
async fn order_find_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::OrderFindById, 1),
        ExpectedCalls {
            order_find: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn first_stock_find_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::StockFindByProductId, 1),
        ExpectedCalls {
            order_find: 1,
            stock_find: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn second_stock_find_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::StockFindByProductId, 2),
        ExpectedCalls {
            order_find: 1,
            stock_find: 2,
            stock_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn first_stock_update_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::StockUpdate, 1),
        ExpectedCalls {
            order_find: 1,
            stock_find: 1,
            stock_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn second_stock_update_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::StockUpdate, 2),
        ExpectedCalls {
            order_find: 1,
            stock_find: 2,
            stock_update: 2,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn order_update_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::OrderUpdate, 1),
        ExpectedCalls {
            order_find: 1,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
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
            order_find: 1,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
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
            order_find: 1,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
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
            order_find: 1,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}
