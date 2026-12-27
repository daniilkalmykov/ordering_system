use async_trait::async_trait;

use crate::{IdempotencyKey, OrderId, ProductId, RepositoryError};

#[derive(Debug, PartialEq, Eq)]
pub enum CreationKeyClaim {
    Claimed,
    Replay(OrderId),
    Mismatch,
}

#[async_trait]
pub trait OrderCreationKeys {
    async fn claim_creation_key(
        &mut self,
        key: &IdempotencyKey,
        items: &[(ProductId, u32)],
        proposed_id: OrderId,
    ) -> Result<CreationKeyClaim, RepositoryError>;
}
