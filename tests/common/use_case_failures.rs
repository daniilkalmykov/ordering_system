#![allow(dead_code)]

use crate::common::{CommitFault, FaultController, FaultDatabase, FaultPoint};
use ordering_system::{
    Cancelled, Completed, Confirmed, Database, Money, Order, OrderId, OrderItem, OrderReader,
    OrderRepository, Pending, Product, ProductId, ProductReader, ProductRepository, ReadDatabase,
    Stock, StockReader, StockRepository, UnitOfWork,
};

#[derive(Debug, Clone, Copy)]
pub enum Failure {
    Repository(FaultPoint, usize),
    Begin,
    Commit,
    CommitUnknownBeforeApply,
    CommitUnknownAfterApply,
}

impl Failure {
    pub fn inject(self, controller: &FaultController) {
        controller.reset();

        match self {
            Self::Repository(point, occurrence) => controller.fail_on(point, occurrence),
            Self::Begin => controller.fail_on(FaultPoint::Begin, 1),
            Self::Commit => controller.fail_on(FaultPoint::Commit, 1),
            Self::CommitUnknownBeforeApply => {
                controller.fail_commit_on(1, CommitFault::OutcomeUnknownBeforeApply);
            }
            Self::CommitUnknownAfterApply => {
                controller.fail_commit_on(1, CommitFault::OutcomeUnknownAfterApply);
            }
        }
    }

    pub fn persists_changes(self) -> bool {
        matches!(self, Self::CommitUnknownAfterApply)
    }

    pub fn assert_calls(self, controller: &FaultController, expected: ExpectedCalls) {
        assert_calls(
            controller,
            1,
            if matches!(
                self,
                Self::Commit | Self::CommitUnknownBeforeApply | Self::CommitUnknownAfterApply
            ) {
                1
            } else {
                0
            },
            expected,
        );
    }
}

#[derive(Debug, Default)]
pub struct ExpectedCalls {
    pub product_find: usize,
    pub product_find_all: usize,
    pub product_insert: usize,
    pub product_update: usize,
    pub stock_find: usize,
    pub stock_insert: usize,
    pub stock_update: usize,
    pub order_find: usize,
    pub order_insert: usize,
    pub order_update: usize,
    pub order_claim_key: usize,
}

pub fn assert_calls(
    controller: &FaultController,
    begin: usize,
    commit: usize,
    expected: ExpectedCalls,
) {
    for (point, count) in [
        (FaultPoint::Begin, begin),
        (FaultPoint::Commit, commit),
        (FaultPoint::ProductFindById, expected.product_find),
        (FaultPoint::ProductFindAll, expected.product_find_all),
        (FaultPoint::ProductInsert, expected.product_insert),
        (FaultPoint::ProductUpdate, expected.product_update),
        (FaultPoint::StockFindByProductId, expected.stock_find),
        (FaultPoint::StockInsert, expected.stock_insert),
        (FaultPoint::StockUpdate, expected.stock_update),
        (FaultPoint::OrderFindById, expected.order_find),
        (FaultPoint::OrderInsert, expected.order_insert),
        (FaultPoint::OrderUpdate, expected.order_update),
        (FaultPoint::OrderClaimKey, expected.order_claim_key),
    ] {
        assert_eq!(
            controller.call_count(point),
            count,
            "Unexpected call count for {point:?}"
        );
    }
}

pub fn setup() -> (FaultDatabase, FaultController) {
    let controller = FaultController::new();
    let db = FaultDatabase::new(controller.clone());
    (db, controller)
}

pub fn two_products() -> [Product; 2] {
    [
        Product::new(ProductId::new(), "Product A", Money::new(100)),
        Product::new(ProductId::new(), "Product B", Money::new(200)),
    ]
}

pub async fn assert_products(db: &FaultDatabase, expected: &[Product]) {
    let actual = db.product_reader().find_all().await.unwrap();

    assert_eq!(actual.len(), expected.len(), "Product count changed");

    for product in expected {
        assert!(
            actual.contains(product),
            "Missing or modified product: {product:?}"
        );
    }
}

pub async fn assert_order_absent(db: &FaultDatabase, order_id: OrderId) {
    let reader = db.order_reader();

    assert_eq!(reader.find_by_id::<Pending>(order_id).await, Ok(None));
    assert_eq!(reader.find_by_id::<Confirmed>(order_id).await, Ok(None));
    assert_eq!(reader.find_by_id::<Cancelled>(order_id).await, Ok(None));
    assert_eq!(reader.find_by_id::<Completed>(order_id).await, Ok(None));
}

#[derive(Debug, Clone, Copy)]
pub enum InitialOrderState {
    Pending,
    Confirmed,
}

#[derive(Debug, Clone, Copy)]
pub enum CommittedOrderState {
    Confirmed,
    Completed,
    Cancelled,
}

pub struct OrderFixture {
    pub products: [Product; 2],
    stocks: [Stock; 2],
    pending_order: Order<Pending>,
    state: InitialOrderState,
}

impl OrderFixture {
    pub async fn seed(db: &mut FaultDatabase, state: InitialOrderState) -> Self {
        let products = two_products();
        let mut stocks: [Stock; 2] = std::array::from_fn(|i| Stock::new(*products[i].id(), 10));

        if matches!(state, InitialOrderState::Confirmed) {
            for stock in &mut stocks {
                stock.reserve(2).unwrap();
            }
        }

        let pending_order = Order::new(
            OrderId::new(),
            products
                .iter()
                .map(|product| OrderItem::new(*product.id(), 2, *product.price()).unwrap())
                .collect(),
        )
        .unwrap();

        let mut tx = db.begin().await.unwrap();
        for product in &products {
            tx.products().insert(product.clone()).await.unwrap();
        }
        for stock in &stocks {
            tx.stocks().insert(stock.clone()).await.unwrap();
        }
        tx.orders().insert(pending_order.clone()).await.unwrap();
        if matches!(state, InitialOrderState::Confirmed) {
            tx.orders()
                .update(pending_order.clone().confirm())
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();

        Self {
            products,
            stocks,
            pending_order,
            state,
        }
    }

    pub fn order_id(&self) -> OrderId {
        *self.pending_order.id()
    }

    pub async fn assert_unchanged(&self, db: &FaultDatabase) {
        self.assert_order_and_stocks_unchanged(db).await;
        assert_products(db, &self.products).await;
    }

    pub async fn assert_order_and_stocks_unchanged(&self, db: &FaultDatabase) {
        let order_id = self.order_id();
        let reader = db.order_reader();

        match self.state {
            InitialOrderState::Pending => {
                assert_eq!(
                    reader.find_by_id::<Pending>(order_id).await,
                    Ok(Some(self.pending_order.clone()))
                );
                assert_eq!(reader.find_by_id::<Confirmed>(order_id).await, Ok(None));
            }
            InitialOrderState::Confirmed => {
                assert_eq!(reader.find_by_id::<Pending>(order_id).await, Ok(None));
                assert_eq!(
                    reader.find_by_id::<Confirmed>(order_id).await,
                    Ok(Some(self.pending_order.clone().confirm()))
                );
            }
        }
        assert_eq!(reader.find_by_id::<Cancelled>(order_id).await, Ok(None));
        assert_eq!(reader.find_by_id::<Completed>(order_id).await, Ok(None));

        let (available, reserved) = match self.state {
            InitialOrderState::Pending => (10, 0),
            InitialOrderState::Confirmed => (8, 2),
        };

        for expected_stock in &self.stocks {
            let stock = db
                .stock_reader()
                .find_by_product_id(*expected_stock.product_id())
                .await
                .unwrap()
                .expect("Previously committed stock must still exist");
            assert_eq!(stock.available(), available);
            assert_eq!(stock.reserved(), reserved);
            assert_eq!(&stock, expected_stock);
        }
    }

    pub async fn assert_committed(&self, db: &FaultDatabase, state: CommittedOrderState) {
        let order_id = self.order_id();
        let reader = db.order_reader();

        assert_eq!(reader.find_by_id::<Pending>(order_id).await, Ok(None));
        assert_eq!(
            reader.find_by_id::<Confirmed>(order_id).await,
            Ok(matches!(state, CommittedOrderState::Confirmed)
                .then(|| self.pending_order.clone().confirm()))
        );
        assert_eq!(
            reader.find_by_id::<Completed>(order_id).await,
            Ok(matches!(state, CommittedOrderState::Completed).then(|| self
                .pending_order
                .clone()
                .confirm()
                .complete()))
        );
        assert_eq!(
            reader.find_by_id::<Cancelled>(order_id).await,
            Ok(
                matches!(state, CommittedOrderState::Cancelled).then(|| match self.state {
                    InitialOrderState::Pending => self.pending_order.clone().cancel(),
                    InitialOrderState::Confirmed => self.pending_order.clone().confirm().cancel(),
                })
            )
        );

        let (available, reserved) = match state {
            CommittedOrderState::Confirmed => (8, 2),
            CommittedOrderState::Completed => (8, 0),
            CommittedOrderState::Cancelled => (10, 0),
        };

        for product in &self.products {
            let product_id = *product.id();
            assert_eq!(
                db.stock_reader().find_by_product_id(product_id).await,
                Ok(Some(
                    Stock::restore(product_id, available, reserved).unwrap()
                ))
            );
        }

        assert_products(db, &self.products).await;
    }
}
