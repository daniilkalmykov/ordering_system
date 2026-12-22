use async_trait::async_trait;

use super::StockRow;
use crate::{
    PostgresSession, ProductId, RepositoryError, Stock, StockReader, StockRepository,
    map_sqlx_error,
};

pub struct PostgresStockRepository {
    session: PostgresSession,
}

impl PostgresStockRepository {
    pub fn new(session: PostgresSession) -> Self {
        Self { session }
    }
}

#[async_trait]
impl StockRepository for PostgresStockRepository {
    async fn insert(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let result = sqlx::query::<_>(
            "INSERT INTO stocks (product_id, available, reserved)
            VALUES ($1, $2, $3)
            ON CONFLICT (product_id) DO NOTHING",
        )
        .bind(*stock.product_id().as_uuid())
        .bind(i64::from(stock.available()))
        .bind(i64::from(stock.reserved()))
        .execute(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::AlreadyExists);
        }

        Ok(())
    }

    async fn update(&mut self, stock: Stock) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let result = sqlx::query::<_>(
            "UPDATE stocks
            SET available = $1,
                reserved = $2
            WHERE product_id = $3",
        )
        .bind(i64::from(stock.available()))
        .bind(i64::from(stock.reserved()))
        .bind(*stock.product_id().as_uuid())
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
impl StockReader for PostgresStockRepository {
    async fn find_by_product_id(&self, id: ProductId) -> Result<Option<Stock>, RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let row = sqlx::query_as::<_, StockRow>(
            "SELECT product_id, available, reserved
            FROM stocks
            WHERE product_id = $1",
        )
        .bind(*id.as_uuid())
        .fetch_optional(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        row.map(Stock::try_from).transpose()
    }
}
