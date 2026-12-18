use async_trait::async_trait;
use ordering_system::{
    Database, InMemoryOrderRepository, InMemoryProductRepository, InMemoryStockRepository,
    ReadDatabase, TransactionError,
};

use crate::common::{
    FaultController, FaultOrderRepository, FaultPoint, FaultProductRepository, FaultStockRepository,
};

use super::FaultUnitOfWork;

pub struct FaultDatabase {
    pub(super) products: FaultProductRepository,
    pub(super) stocks: FaultStockRepository,
    pub(super) orders: FaultOrderRepository,
    controller: FaultController,
}

impl FaultDatabase {
    pub fn new(controller: FaultController) -> Self {
        Self {
            products: FaultProductRepository::new(
                InMemoryProductRepository::new(),
                controller.clone(),
            ),
            stocks: FaultStockRepository::new(InMemoryStockRepository::new(), controller.clone()),
            orders: FaultOrderRepository::new(InMemoryOrderRepository::new(), controller.clone()),
            controller,
        }
    }
}

impl ReadDatabase for FaultDatabase {
    type Products = FaultProductRepository;
    type Stocks = FaultStockRepository;
    type Orders = FaultOrderRepository;

    fn product_reader(&self) -> &Self::Products {
        &self.products
    }

    fn stock_reader(&self) -> &Self::Stocks {
        &self.stocks
    }

    fn order_reader(&self) -> &Self::Orders {
        &self.orders
    }
}

#[async_trait]
impl Database for FaultDatabase {
    type Transaction<'a>
        = super::FaultUnitOfWork<'a>
    where
        Self: 'a;

    async fn begin(&mut self) -> Result<Self::Transaction<'_>, TransactionError> {
        if self.controller.should_fail(FaultPoint::Begin) {
            return Err(TransactionError::BeginFailed);
        }

        let products = self.products.clone();
        let stocks = self.stocks.clone();
        let orders = self.orders.clone();
        let controller = self.controller.clone();

        Ok(FaultUnitOfWork::<'_>::new(
            self, products, stocks, orders, controller,
        ))
    }
}
