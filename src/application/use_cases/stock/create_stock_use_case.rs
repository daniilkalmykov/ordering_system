use crate::{
    Database, ProductId, ProductReader, RepositoryError, Stock, StockRepository, TransactionError,
    UnitOfWork,
};

pub struct CreateStockUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> CreateStockUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(&mut self, command: CreateStockCommand) -> Result<(), CreateStockError> {
        let id = command.product_id;

        let mut transaction = self.database.begin().await?;

        if transaction.products().find_by_id(id).await?.is_none() {
            return Err(CreateStockError::ProductNotFound(id));
        }

        transaction
            .stocks()
            .insert(Stock::new(id, command.initial_quantity))
            .await?;

        transaction.commit().await?;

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
    Transaction(TransactionError),
}

impl From<RepositoryError> for CreateStockError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<TransactionError> for CreateStockError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
