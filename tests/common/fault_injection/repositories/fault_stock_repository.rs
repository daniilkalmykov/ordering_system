use async_trait::async_trait;
use ordering_system::{
    InMemoryStockRepository, ProductId, RepositoryError, Stock, StockReader, StockRepository,
};

use crate::common::{FaultController, FaultPoint};

#[derive(Default, Clone)]
pub struct FaultStockRepository {
    inner: InMemoryStockRepository,
    controller: FaultController,
}

impl FaultStockRepository {
    pub fn new(inner: InMemoryStockRepository, controller: FaultController) -> Self {
        Self { inner, controller }
    }
}

#[async_trait]
impl StockReader for FaultStockRepository {
    async fn find_by_product_id(&self, id: ProductId) -> Result<Option<Stock>, RepositoryError> {
        if self
            .controller
            .should_fail(FaultPoint::StockFindByProductId)
        {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.find_by_product_id(id).await
    }
}

#[async_trait]
impl StockRepository for FaultStockRepository {
    async fn insert(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        if self.controller.should_fail(FaultPoint::StockInsert) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.insert(stock).await
    }

    async fn update(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        if self.controller.should_fail(FaultPoint::StockUpdate) {
            return Err(RepositoryError::StorageFailure);
        }

        self.inner.update(stock).await
    }
}
