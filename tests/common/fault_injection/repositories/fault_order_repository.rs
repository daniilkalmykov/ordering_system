use async_trait::async_trait;
use ordering_system::{
    CreationKeyClaim, IdempotencyKey, InMemoryOrderRepository, Order, OrderCreationKeys, OrderId,
    OrderReader, OrderRepository, Pending, ProductId, RepositoryError, Status,
};

use crate::common::{FaultController, FaultPoint};

#[derive(Default, Clone)]
pub struct FaultOrderRepository {
    inner: InMemoryOrderRepository,
    controller: FaultController,
}

impl FaultOrderRepository {
    pub fn new(inner: InMemoryOrderRepository, controller: FaultController) -> Self {
        Self { inner, controller }
    }
}

#[async_trait]
impl OrderReader for FaultOrderRepository {
    async fn find_by_id<T: Status>(
        &self,
        id: OrderId,
    ) -> Result<Option<Order<T>>, RepositoryError> {
        if self.controller.should_fail(FaultPoint::OrderFindById) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.find_by_id(id).await
    }
}

#[async_trait]
impl OrderRepository for FaultOrderRepository {
    async fn insert(&mut self, order: Order<Pending>) -> Result<(), RepositoryError> {
        self.controller.record_order_insert_attempt(*order.id());
        if self.controller.should_fail(FaultPoint::OrderInsert) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.insert(order).await
    }

    async fn update<T: Status>(&mut self, order: Order<T>) -> Result<(), RepositoryError> {
        if self.controller.should_fail(FaultPoint::OrderUpdate) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.update(order).await
    }
}

#[async_trait]
impl OrderCreationKeys for FaultOrderRepository {
    async fn claim_creation_key(
        &mut self,
        key: &IdempotencyKey,
        items: &[(ProductId, u32)],
        proposed_id: OrderId,
    ) -> Result<CreationKeyClaim, RepositoryError> {
        self.controller.on_order_claim_key()?;

        self.inner.claim_creation_key(key, items, proposed_id).await
    }
}
