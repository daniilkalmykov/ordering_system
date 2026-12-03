use crate::{ProductId, ProductRepository, RepositoryError, Stock, StockRepository};

pub struct CreateStockUseCase<'a, P: ProductRepository, S: StockRepository> {
    stock_repository: &'a mut S,
    product_repository: &'a P,
}

impl<'a, P: ProductRepository, S: StockRepository> CreateStockUseCase<'a, P, S> {
    pub fn new(stock_repository: &'a mut S, product_repository: &'a P) -> Self {
        Self {
            product_repository,
            stock_repository,
        }
    }

    pub async fn execute(&mut self, command: CreateStockCommand) -> Result<(), CreateStockError> {
        let id = command.product_id;

        if self.product_repository.find_by_id(id).await?.is_none() {
            return Err(CreateStockError::ProductNotFound(id));
        }

        self.stock_repository
            .insert(Stock::new(id, command.initial_quantity))
            .await?;

        Ok(())
    }
}

pub struct CreateStockCommand {
    pub product_id: ProductId,
    pub initial_quantity: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CreateStockError {
    Repository(RepositoryError),
    ProductNotFound(ProductId),
}

impl From<RepositoryError> for CreateStockError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}
