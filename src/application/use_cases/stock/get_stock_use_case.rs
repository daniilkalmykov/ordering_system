use crate::{ProductId, RepositoryError, Stock, StockRepository};

pub struct GetStockUseCase<'a, R: StockRepository> {
    repository: &'a R,
}

impl<'a, R: StockRepository> GetStockUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, product_id: ProductId) -> Result<Option<Stock>, GetStockError> {
        let stock = self.repository.find_by_product_id(product_id).await?;

        Ok(stock)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GetStockError {
    Repository(RepositoryError),
}

impl From<RepositoryError> for GetStockError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}
