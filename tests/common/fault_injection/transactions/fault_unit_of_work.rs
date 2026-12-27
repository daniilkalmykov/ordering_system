use async_trait::async_trait;
use ordering_system::{TransactionError, UnitOfWork};

use crate::common::{
    CommitFault, FaultController, FaultOrderRepository, FaultProductRepository,
    FaultStockRepository,
};

use super::FaultDatabase;

pub struct FaultUnitOfWork<'a> {
    database: &'a mut FaultDatabase,
    products: FaultProductRepository,
    stocks: FaultStockRepository,
    orders: FaultOrderRepository,
    controller: FaultController,
}

impl<'a> FaultUnitOfWork<'a> {
    pub(super) fn new(
        database: &'a mut FaultDatabase,
        products: FaultProductRepository,
        stocks: FaultStockRepository,
        orders: FaultOrderRepository,
        controller: FaultController,
    ) -> Self {
        Self {
            database,
            products,
            stocks,
            orders,
            controller,
        }
    }
}

#[async_trait]
impl<'a> UnitOfWork for FaultUnitOfWork<'a> {
    type Products = FaultProductRepository;
    type Stocks = FaultStockRepository;
    type Orders = FaultOrderRepository;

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
        let fault = self.controller.on_commit();

        match fault {
            Some(CommitFault::Conflict) => return Err(TransactionError::Conflict),
            Some(CommitFault::Failed) => {
                return Err(TransactionError::CommitFailed);
            }

            Some(CommitFault::OutcomeUnknownBeforeApply) => {
                return Err(TransactionError::CommitOutcomeUnknown);
            }

            _ => {}
        }

        self.database.orders = self.orders;
        self.database.products = self.products;
        self.database.stocks = self.stocks;

        if let Some(CommitFault::OutcomeUnknownAfterApply) = fault {
            return Err(TransactionError::CommitOutcomeUnknown);
        }

        Ok(())
    }

    async fn rollback(self) -> Result<(), TransactionError> {
        Ok(())
    }
}
