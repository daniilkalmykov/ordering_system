use crate::{
    Database, Money, Product, ProductId, ProductRepository, RepositoryError, TransactionError,
    UnitOfWork,
};

pub struct CreateProductUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> CreateProductUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(
        &mut self,
        command: CreateProductCommand,
    ) -> Result<ProductId, CreateProductError> {
        if command.name.contains('\0') {
            return Err(CreateProductError::InvalidProductName);
        }

        let id = ProductId::new();
        let product = Product::new(id, command.name, command.price);

        let mut transaction = self.database.begin().await?;

        transaction.products().insert(product).await?;

        transaction.commit().await?;
        Ok(id)
    }
}

pub struct CreateProductCommand {
    pub name: String,
    pub price: Money,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CreateProductError {
    Repository(RepositoryError),
    Transaction(TransactionError),
    InvalidProductName,
}

impl From<RepositoryError> for CreateProductError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<TransactionError> for CreateProductError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
