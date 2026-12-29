use async_trait::async_trait;

use crate::{
    InMemoryOrderRepository, InMemoryProductRepository, InMemoryStockRepository, TransactionError,
    UnitOfWork,
};

use super::InMemoryDatabase;

pub struct InMemoryUnitOfWork<'a> {
    database: &'a mut InMemoryDatabase,
    products: InMemoryProductRepository,
    stocks: InMemoryStockRepository,
    orders: InMemoryOrderRepository,
}

impl<'a> InMemoryUnitOfWork<'a> {
    pub(super) fn new(
        database: &'a mut InMemoryDatabase,
        products: InMemoryProductRepository,
        stocks: InMemoryStockRepository,
        orders: InMemoryOrderRepository,
    ) -> Self {
        Self {
            database,
            products,
            stocks,
            orders,
        }
    }
}

#[async_trait]
impl<'a> UnitOfWork for InMemoryUnitOfWork<'a> {
    type Products = InMemoryProductRepository;
    type Stocks = InMemoryStockRepository;
    type Orders = InMemoryOrderRepository;

    fn products(&mut self) -> &mut Self::Products {
        &mut self.products
    }

    fn stocks(&mut self) -> &mut Self::Stocks {
        &mut self.stocks
    }

    fn orders(&mut self) -> &mut Self::Orders {
        &mut self.orders
    }

    async fn commit(self) -> Result<(), TransactionError> {
        if !self.orders.creation_keys_are_valid() {
            return Err(TransactionError::CommitFailed);
        }

        self.database.orders = self.orders;
        self.database.products = self.products;
        self.database.stocks = self.stocks;

        Ok(())
    }

    async fn rollback(self) -> Result<(), TransactionError> {
        Ok(())
    }
}
