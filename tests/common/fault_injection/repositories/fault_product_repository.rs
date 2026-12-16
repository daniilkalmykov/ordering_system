use async_trait::async_trait;
use ordering_system::{
    InMemoryProductRepository, Product, ProductId, ProductReader, ProductRepository,
    RepositoryError,
};

use crate::common::{FaultController, FaultPoint};

#[derive(Default, Clone)]
pub struct FaultProductRepository {
    inner: InMemoryProductRepository,
    controller: FaultController,
}

impl FaultProductRepository {
    pub fn new(inner: InMemoryProductRepository, controller: FaultController) -> Self {
        Self { inner, controller }
    }
}

#[async_trait]
impl ProductReader for FaultProductRepository {
    async fn find_all(&self) -> Result<Vec<Product>, RepositoryError> {
        if self.controller.should_fail(FaultPoint::ProductFindAll) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.find_all().await
    }

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, RepositoryError> {
        if self.controller.should_fail(FaultPoint::ProductFindById) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.find_by_id(id).await
    }
}

#[async_trait]
impl ProductRepository for FaultProductRepository {
    async fn insert(&mut self, product: Product) -> Result<(), RepositoryError> {
        if self.controller.should_fail(FaultPoint::ProductInsert) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.insert(product).await
    }

    async fn update(&mut self, product: Product) -> Result<(), RepositoryError> {
        if self.controller.should_fail(FaultPoint::ProductUpdate) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.update(product).await
    }
}
