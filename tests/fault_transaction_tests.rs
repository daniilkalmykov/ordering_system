pub mod common;

use common::{CommitFault, FaultController, FaultDatabase, FaultPoint};
use ordering_system::{
    Cancelled, Completed, ConfirmOrderCommand, ConfirmOrderError, ConfirmOrderUseCase, Confirmed,
    Database, Money, Order, OrderId, OrderItem, OrderReader, OrderRepository, Pending, Product,
    ProductId, ProductReader, ProductRepository, ReadDatabase, RepositoryError, Stock, StockReader,
    StockRepository,
    TransactionError, UnitOfWork,
};

fn setup() -> (FaultDatabase, FaultController) {
    let controller = FaultController::new();
    let db = FaultDatabase::new(controller.clone());
    (db, controller)
}

fn pending(product_id: ProductId) -> Order<Pending> {
    Order::new(
        OrderId::new(),
        vec![OrderItem::new(product_id, 2, Money::new(100)).unwrap()],
    )
    .unwrap()
}

#[tokio::test]
async fn begin_fails_once_and_database_can_be_reused() {
    let (mut db, controller) = setup();
    controller.fail_on(FaultPoint::Begin, 1);
    assert!(matches!(
        db.begin().await,
        Err(TransactionError::BeginFailed)
    ));
    assert_eq!(controller.call_count(FaultPoint::Begin), 1);
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);
    db.begin().await.unwrap().commit().await.unwrap();
    assert_eq!(controller.call_count(FaultPoint::Begin), 2);
    assert_eq!(controller.call_count(FaultPoint::Commit), 1);
}

#[tokio::test]
async fn repository_insert_fails_once_and_counts_survive_rollback() {
    let (mut db, controller) = setup();
    let product_id = ProductId::new();
    let mut tx = db.begin().await.unwrap();
    controller.fail_on(FaultPoint::StockInsert, 1);
    assert_eq!(
        tx.stocks().insert(Stock::new(product_id, 10)).await,
        Err(RepositoryError::StorageFailure)
    );
    tx.stocks()
        .insert(Stock::new(product_id, 10))
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(controller.call_count(FaultPoint::StockInsert), 2);
    assert_eq!(
        db.stock_reader().find_by_product_id(product_id).await,
        Ok(None)
    );
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);
}

#[tokio::test]
async fn external_controller_reaches_all_readers() {
    let (db, controller) = setup();
    controller.fail_on(FaultPoint::ProductFindAll, 1);
    controller.fail_on(FaultPoint::StockFindByProductId, 1);
    controller.fail_on(FaultPoint::OrderFindById, 1);
    assert_eq!(
        db.product_reader().find_all().await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(ProductId::new()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        db.order_reader()
            .find_by_id::<Pending>(OrderId::new())
            .await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(controller.call_count(FaultPoint::ProductFindAll), 1);
    assert_eq!(controller.call_count(FaultPoint::StockFindByProductId), 1);
    assert_eq!(controller.call_count(FaultPoint::OrderFindById), 1);
}

#[tokio::test]
async fn transaction_and_readers_use_the_same_counter_after_commit() {
    let (mut db, controller) = setup();
    controller.fail_on(FaultPoint::ProductFindAll, 2);
    let mut tx = db.begin().await.unwrap();
    assert_eq!(tx.products().find_all().await, Ok(vec![]));
    tx.commit().await.unwrap();
    assert_eq!(
        db.product_reader().find_all().await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(db.product_reader().find_all().await, Ok(vec![]));
    assert_eq!(controller.call_count(FaultPoint::ProductFindAll), 3);
}

#[tokio::test]
async fn commit_failure_preserves_all_previously_committed_records_and_allows_retry() {
    let (mut db, controller) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "A", Money::new(100));
    let stock = Stock::new(product_id, 10);
    let order = pending(product_id);
    let order_id = *order.id();
    let mut seed = db.begin().await.unwrap();
    seed.products().insert(product.clone()).await.unwrap();
    seed.stocks().insert(stock.clone()).await.unwrap();
    seed.orders().insert(order.clone()).await.unwrap();
    seed.commit().await.unwrap();

    controller.reset();
    controller.fail_on(FaultPoint::Commit, 1);
    let mut new_product = product.clone();
    new_product.deactivate();
    let mut new_stock = stock.clone();
    new_stock.reserve(2).unwrap();
    let confirmed = order.clone().confirm();

    for attempt in 1..=2 {
        let mut tx = db.begin().await.unwrap();
        tx.products().update(new_product.clone()).await.unwrap();
        tx.stocks().update(new_stock.clone()).await.unwrap();
        tx.orders().update(confirmed.clone()).await.unwrap();
        assert_eq!(
            tx.products().find_by_id(product_id).await,
            Ok(Some(new_product.clone()))
        );
        assert_eq!(
            tx.stocks().find_by_product_id(product_id).await,
            Ok(Some(new_stock.clone()))
        );
        assert_eq!(
            tx.orders().find_by_id::<Confirmed>(order_id).await,
            Ok(Some(confirmed.clone()))
        );

        if attempt == 1 {
            assert_eq!(tx.commit().await, Err(TransactionError::CommitFailed));
            assert_eq!(
                db.product_reader().find_by_id(product_id).await,
                Ok(Some(product.clone()))
            );
            assert_eq!(
                db.stock_reader().find_by_product_id(product_id).await,
                Ok(Some(stock.clone()))
            );
            assert_eq!(
                db.order_reader().find_by_id::<Pending>(order_id).await,
                Ok(Some(order.clone()))
            );
            assert_eq!(
                db.order_reader().find_by_id::<Confirmed>(order_id).await,
                Ok(None)
            );
        } else {
            tx.commit().await.unwrap();
            assert_eq!(
                db.product_reader().find_by_id(product_id).await,
                Ok(Some(new_product.clone()))
            );
            assert_eq!(
                db.stock_reader().find_by_product_id(product_id).await,
                Ok(Some(new_stock.clone()))
            );
            assert_eq!(
                db.order_reader().find_by_id::<Confirmed>(order_id).await,
                Ok(Some(confirmed.clone()))
            );
            assert_eq!(
                db.order_reader().find_by_id::<Pending>(order_id).await,
                Ok(None)
            );
        }
        assert_eq!(controller.call_count(FaultPoint::Begin), attempt);
        assert_eq!(controller.call_count(FaultPoint::Commit), attempt);
    }
}

#[tokio::test]
async fn dropping_and_rolling_back_discard_uncommitted_changes() {
    let (mut db, controller) = setup();
    let product_id = ProductId::new();
    for explicit in [false, true] {
        let mut tx = db.begin().await.unwrap();
        tx.stocks()
            .insert(Stock::new(product_id, 10))
            .await
            .unwrap();
        assert_eq!(
            tx.stocks().find_by_product_id(product_id).await,
            Ok(Some(Stock::new(product_id, 10)))
        );
        if explicit {
            tx.rollback().await.unwrap()
        } else {
            drop(tx)
        }
        assert_eq!(
            db.stock_reader().find_by_product_id(product_id).await,
            Ok(None)
        );
    }
    assert_eq!(controller.call_count(FaultPoint::Begin), 2);
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);
}

#[tokio::test]
async fn repository_counts_persist_through_rollback_drop_and_commit_failure() {
    let (mut db, controller) = setup();
    controller.fail_on(FaultPoint::Commit, 1);
    for i in 1..=3 {
        let product_id = ProductId::new();
        let mut tx = db.begin().await.unwrap();
        tx.products()
            .insert(Product::new(product_id, "test", Money::new(100)))
            .await
            .unwrap();
        tx.stocks()
            .insert(Stock::new(product_id, 10))
            .await
            .unwrap();
        tx.orders().insert(pending(product_id)).await.unwrap();
        match i {
            1 => tx.rollback().await.unwrap(),
            2 => drop(tx),
            _ => assert_eq!(tx.commit().await, Err(TransactionError::CommitFailed)),
        }
        assert_eq!(
            [
                controller.call_count(FaultPoint::ProductInsert),
                controller.call_count(FaultPoint::StockInsert),
                controller.call_count(FaultPoint::OrderInsert)
            ],
            [i; 3]
        );
    }
}

#[tokio::test]
async fn confirm_order_observes_second_stock_update_failure() {
    let (mut db, controller) = setup();
    let order_id = OrderId::new();
    let product_ids = [ProductId::new(), ProductId::new()];
    let order = Order::new(
        order_id,
        product_ids
            .iter()
            .map(|&product_id| OrderItem::new(product_id, 2, Money::new(100)).unwrap())
            .collect(),
    )
    .unwrap();
    let mut tx = db.begin().await.unwrap();
    for product_id in product_ids {
        tx.stocks()
            .insert(Stock::new(product_id, 10))
            .await
            .unwrap();
    }
    tx.orders().insert(order.clone()).await.unwrap();
    tx.commit().await.unwrap();

    controller.reset();
    controller.fail_on(FaultPoint::StockUpdate, 2);
    let result = ConfirmOrderUseCase::new(&mut db)
        .execute(ConfirmOrderCommand { order_id })
        .await;
    assert_eq!(
        result,
        Err(ConfirmOrderError::Repository(
            RepositoryError::StorageFailure
        ))
    );

    // Read the counters before the verification queries increment them.
    assert_eq!(controller.call_count(FaultPoint::Begin), 1);
    assert_eq!(controller.call_count(FaultPoint::OrderFindById), 1);
    assert_eq!(controller.call_count(FaultPoint::StockFindByProductId), 2);
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 2);
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 0);
    assert_eq!(controller.call_count(FaultPoint::Commit), 0);

    assert_eq!(
        db.order_reader().find_by_id::<Pending>(order_id).await,
        Ok(Some(order))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Confirmed>(order_id).await,
        Ok(None)
    );
    for product_id in product_ids {
        assert_eq!(
            db.stock_reader().find_by_product_id(product_id).await,
            Ok(Some(Stock::new(product_id, 10)))
        );
    }
}

async fn assert_unknown_commit(fault: CommitFault, persists_changes: bool) {
    let (mut db, controller) = setup();
    let product_id = ProductId::new();
    let product = Product::new(product_id, "A", Money::new(100));
    let stock = Stock::new(product_id, 10);
    let order = pending(product_id);
    let order_id = *order.id();

    let mut seed = db.begin().await.unwrap();
    seed.products().insert(product.clone()).await.unwrap();
    seed.stocks().insert(stock.clone()).await.unwrap();
    seed.orders().insert(order.clone()).await.unwrap();
    seed.commit().await.unwrap();

    controller.reset();
    controller.fail_commit_on(1, fault);

    let mut updated_product = product.clone();
    updated_product.deactivate();
    let mut updated_stock = stock.clone();
    updated_stock.reserve(2).unwrap();
    let confirmed = order.clone().confirm();

    let mut tx = db.begin().await.unwrap();
    tx.products().update(updated_product.clone()).await.unwrap();
    tx.stocks().update(updated_stock.clone()).await.unwrap();
    tx.orders().update(confirmed.clone()).await.unwrap();

    // Verify that all three repositories were actually modified in the transaction.
    assert_eq!(
        tx.products().find_by_id(product_id).await,
        Ok(Some(updated_product.clone()))
    );
    assert_eq!(
        tx.stocks().find_by_product_id(product_id).await,
        Ok(Some(updated_stock.clone()))
    );
    assert_eq!(
        tx.orders().find_by_id::<Confirmed>(order_id).await,
        Ok(Some(confirmed.clone()))
    );
    assert_eq!(tx.orders().find_by_id::<Pending>(order_id).await, Ok(None));

    assert_eq!(
        tx.commit().await,
        Err(TransactionError::CommitOutcomeUnknown)
    );
    assert_eq!(controller.call_count(FaultPoint::Begin), 1);
    assert_eq!(controller.call_count(FaultPoint::Commit), 1);
    assert_eq!(controller.call_count(FaultPoint::ProductUpdate), 1);
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 1);
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 1);

    let (expected_product, expected_stock, expected_pending, expected_confirmed) =
        if persists_changes {
            (updated_product, updated_stock, None, Some(confirmed))
        } else {
            (product, stock, Some(order), None)
        };

    assert_eq!(
        db.product_reader().find_all().await,
        Ok(vec![expected_product.clone()])
    );
    assert_eq!(
        db.product_reader().find_by_id(product_id).await,
        Ok(Some(expected_product))
    );
    assert_eq!(
        db.stock_reader().find_by_product_id(product_id).await,
        Ok(Some(expected_stock))
    );
    assert_eq!(
        db.order_reader().find_by_id::<Pending>(order_id).await,
        Ok(expected_pending)
    );
    assert_eq!(
        db.order_reader().find_by_id::<Confirmed>(order_id).await,
        Ok(expected_confirmed)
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
async fn unknown_before_apply_discards_changes() {
    assert_unknown_commit(CommitFault::OutcomeUnknownBeforeApply, false).await;
}

#[tokio::test]
async fn unknown_after_apply_persists_changes() {
    assert_unknown_commit(CommitFault::OutcomeUnknownAfterApply, true).await;
}
