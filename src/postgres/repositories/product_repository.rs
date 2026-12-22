use async_trait::async_trait;
use rust_decimal::Decimal;

use super::ProductRow;
use crate::{
    PostgresSession, Product, ProductId, ProductReader, ProductRepository, RepositoryError,
    map_sqlx_error,
};

pub struct PostgresProductRepository {
    session: PostgresSession,
}

impl PostgresProductRepository {
    pub fn new(session: PostgresSession) -> Self {
        Self { session }
    }
}

#[async_trait]
impl ProductRepository for PostgresProductRepository {
    async fn insert(&mut self, product: Product) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let result = sqlx::query::<_>(
            "INSERT INTO products (id, name, price, is_active)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (id) DO NOTHING",
        )
        .bind(*product.id().as_uuid())
        .bind(product.name())
        .bind(Decimal::from(product.price().as_minor_units()))
        .bind(product.is_active())
        .execute(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::AlreadyExists);
        }

        Ok(())
    }

    async fn update(&mut self, product: Product) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let result = sqlx::query::<_>(
            "UPDATE products
            SET name = $1,
                price = $2,
                is_active = $3
            WHERE id = $4",
        )
        .bind(product.name())
        .bind(Decimal::from(product.price().as_minor_units()))
        .bind(product.is_active())
        .bind(*product.id().as_uuid())
        .execute(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound);
        }

        Ok(())
    }
}

#[async_trait]
impl ProductReader for PostgresProductRepository {
    async fn find_all(&self) -> Result<Vec<Product>, RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let rows = sqlx::query_as::<_, ProductRow>(
            "SELECT id, name, price, is_active
                    FROM products",
        )
        .fetch_all(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(Product::try_from).collect()
    }

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let row = sqlx::query_as::<_, ProductRow>(
            "SELECT id, name, price, is_active
             FROM products
             WHERE id = $1",
        )
        .bind(*id.as_uuid())
        .fetch_optional(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        row.map(Product::try_from).transpose()
    }
}
