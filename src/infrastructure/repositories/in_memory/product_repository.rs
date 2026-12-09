use std::collections::{HashMap, hash_map::Entry};

use async_trait::async_trait;

use crate::{Product, ProductId, ProductReader, ProductRepository, RepositoryError};

#[derive(Default, Clone)]
pub struct InMemoryProductRepository {
    items: HashMap<ProductId, Product>,
}

impl InMemoryProductRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl ProductReader for InMemoryProductRepository {
    async fn find_all(&self) -> Result<Vec<Product>, RepositoryError> {
        Ok(self.items.values().cloned().collect())
    }

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, RepositoryError> {
        Ok(self.items.get(&id).cloned())
    }
}

#[async_trait]
impl ProductRepository for InMemoryProductRepository {
    async fn insert(&mut self, product: Product) -> Result<(), RepositoryError> {
        if let Entry::Vacant(entry) = self.items.entry(*product.id()) {
            entry.insert(product);

            return Ok(());
        }

        Err(RepositoryError::AlreadyExists)
    }

    async fn update(&mut self, product: Product) -> Result<(), RepositoryError> {
        if let Some(found_product) = self.items.get_mut(product.id()) {
            *found_product = product;

            return Ok(());
        }

        Err(RepositoryError::NotFound)
    }
}
