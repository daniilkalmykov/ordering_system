//! Retry coverage for the public execute() methods. No PostgreSQL required.
//! cargo test --locked --test order_action_retry_tests

pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::{CommitFault, FaultController, FaultDatabase, FaultPoint};
use ordering_system::{
    ApiError, CancelOrderCommand, CancelOrderUseCase, CompleteOrderCommand, CompleteOrderUseCase,
    ConfirmOrderCommand, ConfirmOrderUseCase, OrderId,
};
use support::{
    CommittedOrderState, ExpectedCalls, InitialOrderState, OrderFixture, assert_calls, setup,
};

#[derive(Clone, Copy, Debug)]
enum Action {
    Confirm,
    Cancel,
    Complete,
}

const ACTIONS: [Action; 3] = [Action::Confirm, Action::Cancel, Action::Complete];

impl Action {
    async fn seed(self) -> (FaultDatabase, FaultController, OrderFixture) {
        let initial = match self {
            Self::Confirm => InitialOrderState::Pending,
            Self::Cancel | Self::Complete => InitialOrderState::Confirmed,
        };
        let (mut db, controller) = setup();
        let fixture = OrderFixture::seed(&mut db, initial).await;
        controller.reset();
        (db, controller, fixture)
    }

    async fn run(self, db: &mut FaultDatabase, order_id: OrderId) -> Result<(), ApiError> {
        match self {
            Self::Confirm => ConfirmOrderUseCase::new(db)
                .execute(ConfirmOrderCommand { order_id })
                .await
                .map_err(Into::into),
            Self::Cancel => CancelOrderUseCase::new(db)
                .execute(CancelOrderCommand { order_id })
                .await
                .map_err(Into::into),
            Self::Complete => CompleteOrderUseCase::new(db)
                .execute(CompleteOrderCommand { order_id })
                .await
                .map_err(Into::into),
        }
    }

    fn final_state(self) -> CommittedOrderState {
        match self {
            Self::Confirm => CommittedOrderState::Confirmed,
            Self::Cancel => CommittedOrderState::Cancelled,
            Self::Complete => CommittedOrderState::Completed,
        }
    }

    fn check_attempts(self, controller: &FaultController, attempts: usize, commits: usize) {
        // A confirmed cancellation first checks for a Pending order.
        let reads = if matches!(self, Self::Cancel) { 2 } else { 1 };
        assert_calls(
            controller,
            attempts,
            commits,
            ExpectedCalls {
                order_find: reads * attempts,
                stock_find: 2 * attempts,
                stock_update: 2 * attempts,
                order_update: commits,
                ..Default::default()
            },
        );
        // Every failed attempt reached the second item. Each retry starts at the first.
        let writes = controller.stock_updates();
        assert_ne!(writes[0], writes[1]);
        assert_eq!(writes, writes[..2].repeat(attempts), "{self:?}");
    }
}

#[tokio::test]
async fn stock_conflict_then_commit_conflict_succeeds_on_third_attempt() {
    for action in ACTIONS {
        let (mut db, controller, order) = action.seed().await;
        controller.conflict_on(FaultPoint::StockUpdate, &[2]);
        // The first attempt never reaches COMMIT. The first COMMIT belongs to attempt two.
        controller.conflict_on(FaultPoint::Commit, &[1]);
        assert_eq!(
            action.run(&mut db, order.order_id()).await,
            Ok(()),
            "{action:?}"
        );
        action.check_attempts(&controller, 3, 2);
        order.assert_committed(&db, action.final_state()).await;
    }
}

#[tokio::test]
async fn three_stock_or_commit_conflicts_leave_the_order_unchanged() {
    for action in ACTIONS {
        for (point, calls, commits) in [
            (FaultPoint::StockUpdate, [2, 4, 6], 0),
            (FaultPoint::Commit, [1, 2, 3], 3),
        ] {
            let (mut db, controller, order) = action.seed().await;
            controller.conflict_on(point, &calls);
            assert_eq!(
                action.run(&mut db, order.order_id()).await,
                Err(ApiError::Conflict),
                "{action:?} at {point:?}"
            );
            action.check_attempts(&controller, 3, commits);
            order.assert_unchanged(&db).await;
        }
    }
}

#[tokio::test]
async fn unknown_commit_after_conflict_stops_retries_immediately() {
    for action in ACTIONS {
        for fault in [
            CommitFault::OutcomeUnknownBeforeApply,
            CommitFault::OutcomeUnknownAfterApply,
        ] {
            let (mut db, controller, order) = action.seed().await;
            controller.conflict_on(FaultPoint::StockUpdate, &[2]);
            controller.fail_commit_on(1, fault);
            assert_eq!(
                action.run(&mut db, order.order_id()).await,
                Err(ApiError::CommitOutcomeUnknown),
                "{action:?} with {fault:?}"
            );
            action.check_attempts(&controller, 2, 1);
            if matches!(fault, CommitFault::OutcomeUnknownAfterApply) {
                order.assert_committed(&db, action.final_state()).await;
            } else {
                order.assert_unchanged(&db).await;
            }
        }
    }
}

#[tokio::test]
async fn pending_cancel_retries_commit_without_touching_stocks() {
    let (mut db, controller) = setup();
    let order = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
    controller.reset();
    controller.conflict_on(FaultPoint::Commit, &[1]);
    assert_eq!(Action::Cancel.run(&mut db, order.order_id()).await, Ok(()));
    assert_calls(
        &controller,
        2,
        2,
        ExpectedCalls {
            order_find: 2,
            order_update: 2,
            ..Default::default()
        },
    );
    order
        .assert_committed(&db, CommittedOrderState::Cancelled)
        .await;
}
