use std::collections::{HashMap, hash_map::Entry};

use async_trait::async_trait;

use crate::{ProductId, RepositoryError, Stock, StockReader, StockRepository};

#[derive(Default, Clone)]
pub struct InMemoryStockRepository {
    items: HashMap<ProductId, Stock>,
}

impl InMemoryStockRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl StockReader for InMemoryStockRepository {
    async fn find_by_product_id(&self, id: ProductId) -> Result<Option<Stock>, RepositoryError> {
        Ok(self.items.get(&id).cloned())
    }
}

#[async_trait]
impl StockRepository for InMemoryStockRepository {
    async fn insert(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        if let Entry::Vacant(entry) = self.items.entry(*stock.product_id()) {
            entry.insert(stock);

            return Ok(());
        }

        Err(RepositoryError::AlreadyExists)
    }

    async fn update(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        if let Some(found_stock) = self.items.get_mut(stock.product_id()) {
            *found_stock = stock;

            return Ok(());
        }

        Err(RepositoryError::NotFound)
    }
}
