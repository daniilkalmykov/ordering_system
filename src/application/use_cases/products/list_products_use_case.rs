use crate::{Product, ProductRepository, RepositoryError};

pub struct ListProductsUseCase<'a, R: ProductRepository> {
    repository: &'a R,
}

impl<'a, R: ProductRepository> ListProductsUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self) -> Result<Vec<Product>, ListProductsError> {
        let products = self.repository.find_all().await?;

        Ok(products)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ListProductsError {
    Repository(RepositoryError),
}

impl From<RepositoryError> for ListProductsError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}
