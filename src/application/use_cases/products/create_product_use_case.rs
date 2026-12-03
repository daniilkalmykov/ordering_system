use crate::{Money, Product, ProductId, ProductRepository, RepositoryError};

pub struct CreateProductUseCase<'a, R: ProductRepository> {
    repository: &'a mut R,
}

impl<'a, R: ProductRepository> CreateProductUseCase<'a, R> {
    pub fn new(repository: &'a mut R) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &mut self,
        command: CreateProductCommand,
    ) -> Result<ProductId, CreateProductError> {
        let id = ProductId::new();
        let product = Product::new(id, &command.name, command.price);

        self.repository.insert(product).await?;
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
}

impl From<RepositoryError> for CreateProductError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}
