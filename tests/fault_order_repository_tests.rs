pub mod common;

use common::{FaultController, FaultOrderRepository, FaultPoint};

use ordering_system::{
    Cancelled, Completed, Confirmed, InMemoryOrderRepository, Money, Order, OrderId, OrderItem,
    OrderReader, OrderRepository, Pending, ProductId, RepositoryError,
};

fn setup() -> (FaultOrderRepository, FaultController) {
    let controller = FaultController::new();
    let repository = FaultOrderRepository::new(InMemoryOrderRepository::new(), controller.clone());

    (repository, controller)
}

fn make_order(order_id: OrderId) -> Order<Pending> {
    let items = vec![OrderItem::new(ProductId::new(), 2, Money::new(100)).unwrap()];
    Order::new(order_id, items).unwrap()
}

#[tokio::test]
async fn works_without_faults() {
    let (mut repository, _) = setup();
    let order_id = OrderId::new();
    let pending = make_order(order_id);
    repository.insert(pending.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(pending.clone()))
    );

    let confirmed = pending.confirm();
    repository.update(confirmed.clone()).await.unwrap();

    assert_eq!(
        repository.find_by_id::<Confirmed>(order_id).await,
        Ok(Some(confirmed))
    );
    assert_eq!(repository.find_by_id::<Pending>(order_id).await, Ok(None));
}

#[tokio::test]
async fn find_by_id_returns_storage_failure() {
    let (mut repository, controller) = setup();
    let order_id = OrderId::new();
    let order = make_order(order_id);

    repository.insert(order.clone()).await.unwrap();
    controller.fail_on(FaultPoint::OrderFindById, 1);

    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Err(RepositoryError::StorageFailure)
    );

    // The fault is one-shot; the next read must succeed.
    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(order))
    );
}

#[tokio::test]
async fn insert_failure_does_not_insert_order() {
    let (mut repository, controller) = setup();
    let order_id = OrderId::new();
    let order = make_order(order_id);
    controller.fail_on(FaultPoint::OrderInsert, 1);

    assert_eq!(
        repository.insert(order.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(repository.find_by_id::<Pending>(order_id).await, Ok(None));

    repository.insert(order.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(order))
    );
}

#[tokio::test]
async fn update_failure_preserves_pending_order() {
    let (mut repository, controller) = setup();
    let order_id = OrderId::new();
    let pending = make_order(order_id);
    repository.insert(pending.clone()).await.unwrap();

    let confirmed = pending.clone().confirm();
    controller.fail_on(FaultPoint::OrderUpdate, 1);

    assert_eq!(
        repository.update(confirmed).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(pending))
    );
    assert_eq!(repository.find_by_id::<Confirmed>(order_id).await, Ok(None));
}

#[tokio::test]
async fn second_update_fails() {
    let (mut repository, controller) = setup();
    let order_id = OrderId::new();
    let pending = make_order(order_id);
    repository.insert(pending.clone()).await.unwrap();

    let confirmed = pending.confirm();
    let completed = confirmed.clone().complete();
    controller.fail_on(FaultPoint::OrderUpdate, 2);

    repository.update(confirmed.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id::<Confirmed>(order_id).await,
        Ok(Some(confirmed.clone()))
    );
    assert_eq!(repository.find_by_id::<Pending>(order_id).await, Ok(None));
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 1);

    assert_eq!(
        repository.update(completed.clone()).await,
        Err(RepositoryError::StorageFailure)
    );
    assert_eq!(
        repository.find_by_id::<Confirmed>(order_id).await,
        Ok(Some(confirmed))
    );
    assert_eq!(repository.find_by_id::<Completed>(order_id).await, Ok(None));
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 2);

    repository.update(completed.clone()).await.unwrap();
    assert_eq!(
        repository.find_by_id::<Completed>(order_id).await,
        Ok(Some(completed))
    );
    assert_eq!(repository.find_by_id::<Confirmed>(order_id).await, Ok(None));
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 3);
}

#[tokio::test]
async fn duplicate_insert_preserves_original_error() {
    let (mut repository, _) = setup();
    let order_id = OrderId::new();
    let original = make_order(order_id);
    let duplicate = Order::new(
        order_id,
        vec![OrderItem::new(ProductId::new(), 5, Money::new(200)).unwrap()],
    )
    .unwrap();
    repository.insert(original.clone()).await.unwrap();

    assert_eq!(
        repository.insert(duplicate).await,
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(original))
    );
}

#[tokio::test]
async fn missing_order_update_preserves_original_error() {
    let (mut repository, _) = setup();
    let order_id = OrderId::new();
    let order = make_order(order_id).confirm();

    assert_eq!(
        repository.update(order).await,
        Err(RepositoryError::NotFound)
    );
    assert_eq!(repository.find_by_id::<Pending>(order_id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Confirmed>(order_id).await, Ok(None));
}

#[tokio::test]
async fn wrong_typestate_returns_none() {
    let (mut repository, controller) = setup();
    let order_id = OrderId::new();
    let pending = make_order(order_id);
    repository.insert(pending.clone()).await.unwrap();

    assert_eq!(repository.find_by_id::<Confirmed>(order_id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Completed>(order_id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Cancelled>(order_id).await, Ok(None));
    assert_eq!(
        repository.find_by_id::<Pending>(order_id).await,
        Ok(Some(pending.clone()))
    );

    assert_eq!(controller.call_count(FaultPoint::OrderFindById), 4);

    let confirmed = pending.confirm();
    repository.update(confirmed.clone()).await.unwrap();

    assert_eq!(repository.find_by_id::<Pending>(order_id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Completed>(order_id).await, Ok(None));
    assert_eq!(repository.find_by_id::<Cancelled>(order_id).await, Ok(None));
    assert_eq!(
        repository.find_by_id::<Confirmed>(order_id).await,
        Ok(Some(confirmed))
    );

    assert_eq!(controller.call_count(FaultPoint::OrderFindById), 8);
}
