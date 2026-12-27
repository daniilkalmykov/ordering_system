//! Stage 5. CreateOrderUseCase with fault injection. No PostgreSQL required.
//! cargo test --locked --test create_order_idempotency_tests

pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::{CommitFault, FaultController, FaultDatabase, FaultPoint};
use ordering_system::{
    CreateOrderCommand, CreateOrderError, CreateOrderItemCommand, CreateOrderUseCase, Database,
    IdempotencyKey, OrderId, OrderItem, OrderReader, Pending, Product, ProductRepository,
    ReadDatabase, RepositoryError, TransactionError, UnitOfWork,
};
use support::{ExpectedCalls, assert_calls, assert_order_absent, setup, two_products};

const ORIGINAL: [u32; 2] = [2, 3];
const CHANGED: [u32; 2] = [5, 3];

struct Fixture {
    db: FaultDatabase,
    controller: FaultController,
    products: [Product; 2],
    key: IdempotencyKey,
}

impl Fixture {
    async fn new() -> Self {
        let (mut db, controller) = setup();
        let products = two_products();
        let mut tx = db.begin().await.unwrap();
        for product in &products {
            tx.products().insert(product.clone()).await.unwrap();
        }
        tx.commit().await.unwrap();
        controller.reset();

        Self {
            db,
            controller,
            products,
            key: IdempotencyKey::new("Order-42".to_owned()).unwrap(),
        }
    }

    fn command(&self, quantities: [u32; 2]) -> CreateOrderCommand {
        CreateOrderCommand {
            items: self
                .products
                .iter()
                .zip(quantities)
                .map(|(product, quantity)| CreateOrderItemCommand {
                    product_id: *product.id(),
                    quantity,
                })
                .collect(),
        }
    }

    async fn submit(&mut self, command: CreateOrderCommand) -> Result<OrderId, CreateOrderError> {
        CreateOrderUseCase::new(&mut self.db)
            .execute_with_key(command, &self.key)
            .await
    }

    async fn create(&mut self, quantities: [u32; 2]) -> Result<OrderId, CreateOrderError> {
        self.submit(self.command(quantities)).await
    }

    async fn assert_pending(&self, id: OrderId, quantities: [u32; 2]) {
        let order = self
            .db
            .order_reader()
            .find_by_id::<Pending>(id)
            .await
            .unwrap()
            .expect("Expected a committed Pending order");
        let [first, second] = &self.products;
        assert_eq!(*order.id(), id);
        assert_eq!(
            order.items(),
            [
                OrderItem::new(*first.id(), quantities[0], *first.price()).unwrap(),
                OrderItem::new(*second.id(), quantities[1], *second.price()).unwrap(),
            ]
        );
    }

    // Check the counters before inspecting persisted orders. Reads are counted too.
    fn assert_claims_only(&self, attempts: usize) {
        assert_calls(
            &self.controller,
            attempts,
            0,
            ExpectedCalls {
                order_claim_key: attempts,
                ..Default::default()
            },
        );
        assert!(self.controller.order_insert_attempts().is_empty());
    }

    fn assert_single_insert(&self, attempts: usize, commits: usize) -> OrderId {
        assert_calls(
            &self.controller,
            attempts,
            commits,
            ExpectedCalls {
                order_claim_key: attempts,
                product_find: 2,
                order_insert: 1,
                ..Default::default()
            },
        );
        let ids = self.controller.order_insert_attempts();
        assert_eq!(ids.len(), 1);
        ids[0]
    }

    async fn assert_fresh_creation(&mut self, quantities: [u32; 2]) {
        self.controller.reset();
        let id = self.create(quantities).await.unwrap();
        assert_eq!(self.assert_single_insert(1, 1), id);
        self.assert_pending(id, quantities).await;
    }
}

#[tokio::test]
async fn new_key_creates_order() {
    let mut fixture = Fixture::new().await;
    let id = fixture.create(ORIGINAL).await.unwrap();

    assert_eq!(fixture.assert_single_insert(1, 1), id);
    fixture.assert_pending(id, ORIGINAL).await;
}

#[tokio::test]
async fn same_key_returns_original_order_id() {
    let mut fixture = Fixture::new().await;
    let id = fixture.create(ORIGINAL).await.unwrap();

    assert_eq!(fixture.create(ORIGINAL).await, Ok(id));
    assert_eq!(fixture.assert_single_insert(2, 1), id);
}

#[tokio::test]
async fn replay_does_not_read_products() {
    let mut fixture = Fixture::new().await;
    let id = fixture.create(ORIGINAL).await.unwrap();
    fixture.controller.reset();
    fixture.controller.fail_on(FaultPoint::ProductFindById, 1);

    assert_eq!(fixture.create(ORIGINAL).await, Ok(id));
    fixture.assert_claims_only(1);
}

#[tokio::test]
async fn same_key_with_different_items_is_rejected() {
    let mut fixture = Fixture::new().await;
    let id = fixture.create(ORIGINAL).await.unwrap();
    let mut reversed = fixture.command(ORIGINAL);
    reversed.items.reverse();

    // Keep the quantity at each position unchanged so the IDs alone differ.
    let mut swapped_ids = fixture.command(ORIGINAL);
    swapped_ids.items[0].product_id = *fixture.products[1].id();
    swapped_ids.items[1].product_id = *fixture.products[0].id();

    for command in [fixture.command(CHANGED), reversed, swapped_ids] {
        fixture.controller.reset();
        assert_eq!(
            fixture.submit(command).await,
            Err(CreateOrderError::IdempotencyKeyReused)
        );
        assert_eq!(fixture.create(ORIGINAL).await, Ok(id));
        fixture.assert_claims_only(2);
        fixture.assert_pending(id, ORIGINAL).await;
    }
}

#[tokio::test]
async fn claim_failure_does_not_create_order() {
    let mut fixture = Fixture::new().await;
    fixture.controller.fail_on(FaultPoint::OrderClaimKey, 1);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Repository(
            RepositoryError::StorageFailure
        ))
    );
    fixture.assert_claims_only(1);
}

#[tokio::test]
async fn claim_conflict_retries_transaction() {
    let mut fixture = Fixture::new().await;
    fixture
        .controller
        .conflict_on(FaultPoint::OrderClaimKey, &[1]);

    let id = fixture.create(ORIGINAL).await.unwrap();
    assert_eq!(fixture.assert_single_insert(2, 1), id);
    fixture.assert_pending(id, ORIGINAL).await;
}

#[tokio::test]
async fn claim_conflict_stops_after_attempt_limit() {
    let mut fixture = Fixture::new().await;
    fixture
        .controller
        .conflict_on(FaultPoint::OrderClaimKey, &[1, 2, 3]);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Repository(RepositoryError::Conflict))
    );
    fixture.assert_claims_only(3);
}

#[tokio::test]
async fn insert_failure_does_not_consume_key() {
    let mut fixture = Fixture::new().await;
    fixture.controller.fail_on(FaultPoint::OrderInsert, 1);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Repository(
            RepositoryError::StorageFailure
        ))
    );
    let failed_id = fixture.assert_single_insert(1, 0);
    assert_order_absent(&fixture.db, failed_id).await;

    fixture.assert_fresh_creation(CHANGED).await;
}

#[tokio::test]
async fn commit_failure_does_not_consume_key() {
    let mut fixture = Fixture::new().await;
    fixture.controller.fail_commit_on(1, CommitFault::Failed);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Transaction(
            TransactionError::CommitFailed
        ))
    );
    let failed_id = fixture.assert_single_insert(1, 1);
    assert_order_absent(&fixture.db, failed_id).await;

    fixture.assert_fresh_creation(CHANGED).await;
}

#[tokio::test]
async fn unknown_commit_before_apply_allows_retry() {
    let mut fixture = Fixture::new().await;
    fixture
        .controller
        .fail_commit_on(1, CommitFault::OutcomeUnknownBeforeApply);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Transaction(
            TransactionError::CommitOutcomeUnknown
        ))
    );
    let attempted_id = fixture.assert_single_insert(1, 1);
    assert_order_absent(&fixture.db, attempted_id).await;

    fixture.assert_fresh_creation(ORIGINAL).await;
}

#[tokio::test]
async fn unknown_commit_after_apply_returns_original_id() {
    let mut fixture = Fixture::new().await;
    fixture
        .controller
        .fail_commit_on(1, CommitFault::OutcomeUnknownAfterApply);

    assert_eq!(
        fixture.create(ORIGINAL).await,
        Err(CreateOrderError::Transaction(
            TransactionError::CommitOutcomeUnknown
        ))
    );
    // The caller received no ID. Capture the attempted ID before reset clears it.
    let committed_id = fixture.assert_single_insert(1, 1);
    fixture.assert_pending(committed_id, ORIGINAL).await;

    fixture.controller.reset();
    assert_eq!(fixture.create(ORIGINAL).await, Ok(committed_id));
    fixture.assert_claims_only(1);
    fixture.assert_pending(committed_id, ORIGINAL).await;
}

#[tokio::test]
async fn create_without_key_does_not_claim_key() {
    let mut fixture = Fixture::new().await;
    let first = fixture.command(ORIGINAL);
    let second = fixture.command(ORIGINAL);
    let mut use_case = CreateOrderUseCase::new(&mut fixture.db);

    let first_id = use_case.execute(first).await.unwrap();
    let second_id = use_case.execute(second).await.unwrap();

    assert_ne!(first_id, second_id);
    assert_calls(
        &fixture.controller,
        2,
        2,
        ExpectedCalls {
            order_claim_key: 0,
            product_find: 4,
            order_insert: 2,
            ..Default::default()
        },
    );
    assert_eq!(
        fixture.controller.order_insert_attempts(),
        [first_id, second_id]
    );
    fixture.assert_pending(first_id, ORIGINAL).await;
    fixture.assert_pending(second_id, ORIGINAL).await;
}

#[tokio::test]
async fn commit_conflict_retries_whole_order_creation() {
    let mut fixture = Fixture::new().await;
    fixture.controller.conflict_on(FaultPoint::Commit, &[1]);

    let id = fixture.create(ORIGINAL).await.unwrap();

    assert_calls(
        &fixture.controller,
        2,
        2,
        ExpectedCalls {
            order_claim_key: 2,
            product_find: 4,
            order_insert: 2,
            ..Default::default()
        },
    );

    let attempts = fixture.controller.order_insert_attempts();
    assert_eq!(attempts.len(), 2);
    assert_eq!(id, attempts[1]);

    if attempts[0] != id {
        assert_order_absent(&fixture.db, attempts[0]).await;
    }

    fixture.assert_pending(id, ORIGINAL).await;

    fixture.controller.reset();

    assert_eq!(fixture.create(ORIGINAL).await, Ok(id));
    fixture.assert_claims_only(1);
}
