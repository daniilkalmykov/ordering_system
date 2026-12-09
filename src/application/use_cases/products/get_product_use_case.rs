use crate::{Product, ProductId, ProductReader, RepositoryError};

pub struct GetProductUseCase<'a, R: ProductReader> {
    repository: &'a R,
}

impl<'a, R: ProductReader> GetProductUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, id: ProductId) -> Result<Option<Product>, GetProductError> {
        let product = self.repository.find_by_id(id).await?;

        Ok(product)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GetProductError {
    Repository(RepositoryError),
}

impl From<RepositoryError> for GetProductError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}
