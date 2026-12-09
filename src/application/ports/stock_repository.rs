use async_trait::async_trait;

use super::RepositoryError;
use crate::{ProductId, Stock};

#[async_trait]
pub trait StockReader {
    async fn find_by_product_id(&self, id: ProductId) -> Result<Option<Stock>, RepositoryError>;
}

#[async_trait]
pub trait StockRepository: StockReader {
    async fn insert(&mut self, stock: Stock) -> Result<(), RepositoryError>;
    async fn update(&mut self, stock: Stock) -> Result<(), RepositoryError>;
}
