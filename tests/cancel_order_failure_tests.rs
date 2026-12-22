pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    CancelOrderCommand, CancelOrderError, CancelOrderUseCase, RepositoryError, TransactionError,
};
use support::{ExpectedCalls, Failure, InitialOrderState, OrderFixture, setup};

use crate::support::CommittedOrderState;

async fn assert_failure(state: InitialOrderState, failure: Failure, expected: ExpectedCalls) {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, state).await;

    failure.inject(&controller);
    let result = CancelOrderUseCase::new(&mut db)
        .execute(CancelOrderCommand {
            order_id: fixture.order_id(),
        })
        .await;

    let expected_error = match failure {
        Failure::Repository(_, _) => CancelOrderError::Repository(RepositoryError::StorageFailure),
        Failure::Begin => CancelOrderError::Transaction(TransactionError::BeginFailed),
        Failure::Commit => CancelOrderError::Transaction(TransactionError::CommitFailed),
        Failure::CommitUnknownBeforeApply => {
            CancelOrderError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
        Failure::CommitUnknownAfterApply => {
            CancelOrderError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
    };
    assert_eq!(result, Err(expected_error));

    failure.assert_calls(&controller, expected);

    if failure.persists_changes() {
        fixture
            .assert_committed(&db, CommittedOrderState::Cancelled)
            .await;
    } else {
        fixture.assert_unchanged(&db).await;
    }
}

#[tokio::test]
async fn pending_order_find_failure() {
    assert_failure(
        InitialOrderState::Pending,
        Failure::Repository(FaultPoint::OrderFindById, 1),
        ExpectedCalls {
            order_find: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn pending_order_update_failure() {
    assert_failure(
        InitialOrderState::Pending,
        Failure::Repository(FaultPoint::OrderUpdate, 1),
        ExpectedCalls {
            order_find: 1,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn confirmed_order_find_failure() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::OrderFindById, 2),
        ExpectedCalls {
            order_find: 2,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn first_stock_find_failure() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::StockFindByProductId, 1),
        ExpectedCalls {
            order_find: 2,
            stock_find: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn second_stock_find_failure() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::StockFindByProductId, 2),
        ExpectedCalls {
            order_find: 2,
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
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::StockUpdate, 1),
        ExpectedCalls {
            order_find: 2,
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
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::StockUpdate, 2),
        ExpectedCalls {
            order_find: 2,
            stock_find: 2,
            stock_update: 2,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn confirmed_order_update_failure() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::Repository(FaultPoint::OrderUpdate, 1),
        ExpectedCalls {
            order_find: 2,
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
    assert_failure(
        InitialOrderState::Pending,
        Failure::Begin,
        ExpectedCalls::default(),
    )
    .await;
}

#[tokio::test]
async fn pending_order_commit_failure() {
    assert_failure(
        InitialOrderState::Pending,
        Failure::Commit,
        ExpectedCalls {
            order_find: 1,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn confirmed_order_commit_failure() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::Commit,
        ExpectedCalls {
            order_find: 2,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn pending_commit_unknown_before_apply() {
    assert_failure(
        InitialOrderState::Pending,
        Failure::CommitUnknownBeforeApply,
        ExpectedCalls {
            order_find: 1,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn pending_commit_unknown_after_apply() {
    assert_failure(
        InitialOrderState::Pending,
        Failure::CommitUnknownAfterApply,
        ExpectedCalls {
            order_find: 1,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn confirmed_commit_unknown_before_apply() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::CommitUnknownBeforeApply,
        ExpectedCalls {
            order_find: 2,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn confirmed_commit_unknown_after_apply() {
    assert_failure(
        InitialOrderState::Confirmed,
        Failure::CommitUnknownAfterApply,
        ExpectedCalls {
            order_find: 2,
            stock_find: 2,
            stock_update: 2,
            order_update: 1,
            ..Default::default()
        },
    )
    .await;
}
