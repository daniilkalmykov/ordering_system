use async_trait::async_trait;

use super::TransactionError;
use crate::{OrderRepository, ProductRepository, StockRepository};

#[async_trait]
pub trait UnitOfWork: Send {
    type Products: ProductRepository;
    type Stocks: StockRepository;
    type Orders: OrderRepository;

    fn products(&mut self) -> &mut Self::Products;
    fn stocks(&mut self) -> &mut Self::Stocks;
    fn orders(&mut self) -> &mut Self::Orders;

    async fn commit(self) -> Result<(), TransactionError>;
    async fn rollback(self) -> Result<(), TransactionError>;
}
