use async_trait::async_trait;

use super::TransactionError;
use crate::{OrderCreationKeys, OrderRepository, ProductRepository, StockRepository};

/// Represents an isolated database transaction.
///
/// Changes made through repositories must not become
/// permanent unless the transaction is committed.
///
/// Dropping an uncommitted transaction must discard
/// its changes.
///
/// An implementation must preserve atomicity across
/// all repositories participating in the transaction.
///
/// A commit failure may leave the transaction outcome
/// unknown, depending on the returned TransactionError.
#[async_trait]
pub trait UnitOfWork: Send {
    type Products: ProductRepository;
    type Stocks: StockRepository;
    type Orders: OrderRepository + OrderCreationKeys;

    fn products(&mut self) -> &mut Self::Products;
    fn stocks(&mut self) -> &mut Self::Stocks;
    fn orders(&mut self) -> &mut Self::Orders;

    async fn commit(self) -> Result<(), TransactionError>;
    async fn rollback(self) -> Result<(), TransactionError>;
}
