//! Stage 5.2.3–5.2.4. These tests exercise the application without PostgreSQL.
pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use axum::http::StatusCode;
use common::{CommitFault, FaultController, FaultDatabase, FaultPoint};
use ordering_system::{
    ApiError, CancelOrderCommand, CancelOrderUseCase, Cancelled, CompleteOrderCommand,
    CompleteOrderUseCase, Completed, ConfirmOrderCommand, ConfirmOrderError, ConfirmOrderUseCase,
    Confirmed, CreateOrderCommand, CreateOrderError, CreateOrderItemCommand, CreateOrderUseCase,
    Database, OrderError, OrderId, OrderReader, Pending, ProductId, ProductRepository,
    ReadDatabase, RepositoryError, Stock, StockError, StockReader, StockRepository,
    TransactionError, UnitOfWork,
};
use support::{
    CommittedOrderState, ExpectedCalls, InitialOrderState, OrderFixture, assert_calls, setup,
    two_products,
};

async fn confirm(db: &mut FaultDatabase, order_id: OrderId) -> Result<(), ConfirmOrderError> {
    ConfirmOrderUseCase::new(db)
        .execute(ConfirmOrderCommand { order_id })
        .await
}

fn command(items: &[(ProductId, u32)]) -> CreateOrderCommand {
    CreateOrderCommand {
        items: items
            .iter()
            .map(|&(product_id, quantity)| CreateOrderItemCommand {
                product_id,
                quantity,
            })
            .collect(),
    }
}

// 03. Observe the repository, not a sorting helper in the application.
#[tokio::test]
async fn opposite_item_orders_use_the_same_stock_write_order() {
    let (mut db, controller) = setup();
    let mut products = two_products();
    products.sort_by_key(|product| *product.id().as_uuid());
    let [x, y] = products.each_ref().map(|product| *product.id());
    let mut tx = db.begin().await.unwrap();
    for product in products {
        let id = *product.id();
        tx.products().insert(product).await.unwrap();
        tx.stocks().insert(Stock::new(id, 20)).await.unwrap();
    }
    tx.commit().await.unwrap();

    for complete in [false, true] {
        for items in [[(x, 2), (y, 3)], [(y, 3), (x, 2)]] {
            let order_id = CreateOrderUseCase::new(&mut db)
                .execute(command(&items))
                .await
                .unwrap();
            let pending = db
                .order_reader()
                .find_by_id::<Pending>(order_id)
                .await
                .unwrap()
                .unwrap();
            controller.reset();
            confirm(&mut db, order_id).await.unwrap();
            assert_eq!(controller.stock_updates(), [x, y], "confirm {items:?}");
            let confirmed = pending.confirm();
            assert_eq!(
                db.order_reader().find_by_id::<Confirmed>(order_id).await,
                Ok(Some(confirmed.clone()))
            );

            controller.reset();
            if complete {
                CompleteOrderUseCase::new(&mut db)
                    .execute(CompleteOrderCommand { order_id })
                    .await
                    .unwrap();
                assert_eq!(controller.stock_updates(), [x, y], "complete {items:?}");
                assert_eq!(
                    db.order_reader().find_by_id::<Completed>(order_id).await,
                    Ok(Some(confirmed.complete()))
                );
            } else {
                CancelOrderUseCase::new(&mut db)
                    .execute(CancelOrderCommand { order_id })
                    .await
                    .unwrap();
                assert_eq!(controller.stock_updates(), [x, y], "cancel {items:?}");
                assert_eq!(
                    db.order_reader().find_by_id::<Cancelled>(order_id).await,
                    Ok(Some(confirmed.cancel()))
                );
            }
        }
    }
}

fn assert_attempts(controller: &FaultController, attempts: usize, commits: usize) {
    // Every attempt reaches the second stock write. Only attempts without
    // a repository conflict can write the order and reach commit.
    assert_calls(
        controller,
        attempts,
        commits,
        ExpectedCalls {
            order_find: attempts,
            stock_find: 2 * attempts,
            stock_update: 2 * attempts,
            order_update: commits,
            ..Default::default()
        },
    );
    // Both reads and both updates must run again, including the first
    // reservation that succeeded locally in the aborted transaction.
    let writes = controller.stock_updates();
    assert_ne!(writes[0], writes[1]);
    assert_eq!(writes, writes[..2].repeat(attempts));
}

// 05. Exercise errors both during the second write and at COMMIT.
#[tokio::test]
async fn retry_restarts_the_whole_transaction() {
    for (point, occurrence, commits) in
        [(FaultPoint::StockUpdate, 2, 1), (FaultPoint::Commit, 1, 2)]
    {
        let (mut db, controller) = setup();
        let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
        controller.reset();
        controller.conflict_on(point, &[occurrence]);
        let result = confirm(&mut db, fixture.order_id()).await;
        assert_attempts(&controller, 2, commits);
        assert_eq!(result, Ok(()), "expected recovery from {point:?}");
        fixture
            .assert_committed(&db, CommittedOrderState::Confirmed)
            .await;
    }
}

// 06. The fourth attempt would succeed, so retrying forever cannot pass.
#[tokio::test]
async fn retry_stops_after_attempt_limit() {
    for (point, occurrences, commits) in [
        (FaultPoint::StockUpdate, [2, 4, 6], 0),
        (FaultPoint::Commit, [1, 2, 3], 3),
    ] {
        let (mut db, controller) = setup();
        let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
        controller.reset();
        controller.conflict_on(point, &occurrences);
        let error = confirm(&mut db, fixture.order_id()).await.unwrap_err();
        assert_attempts(&controller, 3, commits);
        assert!(matches!(
            error,
            ConfirmOrderError::Repository(RepositoryError::Conflict)
                | ConfirmOrderError::Transaction(TransactionError::Conflict)
        ));
        let api = ApiError::from(error);
        assert_eq!(api.status_code(), StatusCode::CONFLICT);
        assert_eq!(api.code(), "CONFLICT");
        fixture.assert_unchanged(&db).await;
    }
}

// 07. The HTTP status alone is not a reason to repeat a command.
#[tokio::test]
async fn business_errors_are_not_retried() {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Confirmed).await;
    let id = fixture.order_id();
    controller.reset();
    assert_eq!(
        confirm(&mut db, id).await,
        Err(ConfirmOrderError::OrderNotPendingOrNotFound(id))
    );
    assert_calls(
        &controller,
        1,
        0,
        ExpectedCalls {
            order_find: 1,
            ..Default::default()
        },
    );
    fixture.assert_unchanged(&db).await;

    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
    let [a, b] = fixture.products.each_ref().map(|p| *p.id());
    let mut tx = db.begin().await.unwrap();
    tx.stocks().update(Stock::new(b, 1)).await.unwrap();
    tx.commit().await.unwrap();
    controller.reset();
    assert_eq!(
        confirm(&mut db, fixture.order_id()).await,
        Err(ConfirmOrderError::Stock(b, StockError::InsufficientStock))
    );
    assert_eq!(controller.call_count(FaultPoint::Begin), 1);
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);
    assert_eq!(controller.call_count(FaultPoint::OrderFindById), 1);
    assert_eq!(
        db.stock_reader().find_by_product_id(a).await,
        Ok(Some(Stock::new(a, 10)))
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(b).await,
        Ok(Some(Stock::new(b, 1)))
    );
    assert!(
        db.order_reader()
            .find_by_id::<Pending>(fixture.order_id())
            .await
            .unwrap()
            .is_some()
    );

    controller.reset();
    let invalid = CreateOrderUseCase::new(&mut db)
        .execute(command(&[(a, 0)]))
        .await;
    assert_eq!(
        invalid,
        Err(CreateOrderError::Order(OrderError::ZeroQuantity))
    );
    // Input validation may also happen before the transaction is opened.
    assert!(controller.call_count(FaultPoint::Begin) <= 1);
    assert_eq!(controller.call_count(FaultPoint::OrderInsert), 0);
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);
}

// 08. Both faults report the same error, but leave different durable states.
#[tokio::test]
async fn unknown_commit_outcome_is_not_retried_blindly() {
    for fault in [
        CommitFault::OutcomeUnknownBeforeApply,
        CommitFault::OutcomeUnknownAfterApply,
    ] {
        let (mut db, controller) = setup();
        let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
        controller.reset();
        controller.fail_commit_on(1, fault);
        let result = confirm(&mut db, fixture.order_id()).await;
        assert_eq!(
            result,
            Err(ConfirmOrderError::Transaction(
                TransactionError::CommitOutcomeUnknown
            ))
        );
        assert_attempts(&controller, 1, 1);
        if matches!(fault, CommitFault::OutcomeUnknownAfterApply) {
            fixture
                .assert_committed(&db, CommittedOrderState::Confirmed)
                .await;
        } else {
            fixture.assert_unchanged(&db).await;
        }
    }
}
