use async_trait::async_trait;
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::{
    Database, PostgresOrderRepository, PostgresProductRepository, PostgresSession,
    PostgresStockRepository, PostgresUnitOfWork, ReadDatabase, TransactionError,
};

pub struct PostgresDatabase {
    pool: PgPool,
    products: PostgresProductRepository,
    stocks: PostgresStockRepository,
    orders: PostgresOrderRepository,
}

impl PostgresDatabase {
    pub async fn connect(database_url: &str, max_connections: u32) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(database_url)
            .await?;

        let products = PostgresProductRepository::new(PostgresSession::Pool(pool.clone()));
        let stocks = PostgresStockRepository::new(PostgresSession::Pool(pool.clone()));
        let orders = PostgresOrderRepository::new(PostgresSession::Pool(pool.clone()));

        Ok(Self {
            pool,
            products,
            stocks,
            orders,
        })
    }

    /// Build the database and its readers from the same connection pool.
    pub fn from_pool(pool: PgPool) -> Self {
        let products = PostgresProductRepository::new(PostgresSession::Pool(pool.clone()));
        let stocks = PostgresStockRepository::new(PostgresSession::Pool(pool.clone()));
        let orders = PostgresOrderRepository::new(PostgresSession::Pool(pool.clone()));

        Self {
            pool,
            products,
            stocks,
            orders,
        }
    }

    pub async fn ping(&self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;

        Ok(())
    }
}

#[async_trait]
impl Database for PostgresDatabase {
    type Transaction<'a>
        = PostgresUnitOfWork
    where
        Self: 'a;

    async fn begin(&mut self) -> Result<Self::Transaction<'_>, TransactionError> {
        let transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| TransactionError::BeginFailed)?;

        Ok(PostgresUnitOfWork::new(transaction))
    }
}

impl ReadDatabase for PostgresDatabase {
    type Products = PostgresProductRepository;
    type Stocks = PostgresStockRepository;
    type Orders = PostgresOrderRepository;

    fn product_reader(&self) -> &Self::Products {
        &self.products
    }

    fn stock_reader(&self) -> &Self::Stocks {
        &self.stocks
    }

    fn order_reader(&self) -> &Self::Orders {
        &self.orders
    }
}
