use async_trait::async_trait;

use super::RepositoryError;
use crate::{Product, ProductId};

#[async_trait]
pub trait ProductReader {
    async fn find_all(&self) -> Result<Vec<Product>, RepositoryError>;
    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, RepositoryError>;
}

#[async_trait]
pub trait ProductRepository: ProductReader {
    async fn insert(&mut self, product: Product) -> Result<(), RepositoryError>;
    async fn update(&mut self, product: Product) -> Result<(), RepositoryError>;
}
