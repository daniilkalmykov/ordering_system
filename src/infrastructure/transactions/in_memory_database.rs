use crate::{
    Database, InMemoryOrderRepository, InMemoryProductRepository, InMemoryStockRepository,
    ReadDatabase,
};

use super::InMemoryUnitOfWork;

#[derive(Default)]
pub struct InMemoryDatabase {
    pub(super) products: InMemoryProductRepository,
    pub(super) stocks: InMemoryStockRepository,
    pub(super) orders: InMemoryOrderRepository,
}

impl InMemoryDatabase {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ReadDatabase for InMemoryDatabase {
    type Products = InMemoryProductRepository;

    type Stocks = InMemoryStockRepository;

    type Orders = InMemoryOrderRepository;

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

impl Database for InMemoryDatabase {
    type Transaction<'a>
        = InMemoryUnitOfWork<'a>
    where
        Self: 'a;

    fn begin(&mut self) -> Self::Transaction<'_> {
        let products = self.products.clone();
        let stocks = self.stocks.clone();
        let orders = self.orders.clone();

        InMemoryUnitOfWork::<'_>::new(self, products, stocks, orders)
    }
}
