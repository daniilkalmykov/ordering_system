use async_trait::async_trait;

use super::RepositoryError;
use crate::{Order, OrderId, Pending, Status};

#[async_trait]
pub trait OrderRepository {
    /// Returns the order if it exists in the requested state.
    /// Returns `Ok(None)` if the order does not exist or
    /// its state differs from `T`.
    async fn find_by_id<T: Status>(&self, id: OrderId)
    -> Result<Option<Order<T>>, RepositoryError>;

    async fn insert(&mut self, order: Order<Pending>) -> Result<(), RepositoryError>;

    async fn update<T: Status>(&mut self, order: Order<T>) -> Result<(), RepositoryError>;
}
