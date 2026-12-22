use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{Postgres, Transaction};
use tokio::sync::Mutex;

use crate::{
    PostgresOrderRepository, PostgresProductRepository, PostgresSession, PostgresStockRepository,
    SharedTransaction, TransactionError, UnitOfWork, map_commit_error,
};

pub struct PostgresUnitOfWork {
    transaction: SharedTransaction,
    products: PostgresProductRepository,
    stocks: PostgresStockRepository,
    orders: PostgresOrderRepository,
}

impl PostgresUnitOfWork {
    pub fn new(transaction: Transaction<'static, Postgres>) -> Self {
        let transaction = Arc::new(Mutex::new(transaction));

        let products =
            PostgresProductRepository::new(PostgresSession::Transaction(Arc::clone(&transaction)));

        let stocks =
            PostgresStockRepository::new(PostgresSession::Transaction(Arc::clone(&transaction)));

        let orders =
            PostgresOrderRepository::new(PostgresSession::Transaction(Arc::clone(&transaction)));

        Self {
            transaction,
            products,
            stocks,
            orders,
        }
    }
}

#[async_trait]
impl UnitOfWork for PostgresUnitOfWork {
    type Products = PostgresProductRepository;
    type Stocks = PostgresStockRepository;
    type Orders = PostgresOrderRepository;

    fn products(&mut self) -> &mut Self::Products {
        &mut self.products
    }

    fn stocks(&mut self) -> &mut Self::Stocks {
        &mut self.stocks
    }

    fn orders(&mut self) -> &mut Self::Orders {
        &mut self.orders
    }

    async fn commit(self) -> Result<(), TransactionError> {
        drop(self.products);
        drop(self.stocks);
        drop(self.orders);

        let mutex =
            Arc::try_unwrap(self.transaction).map_err(|_| TransactionError::CommitFailed)?;

        let mut transaction = mutex.into_inner();

        // PostgreSQL accepts COMMIT on an aborted transaction as ROLLBACK.
        // SQLx 0.9.1 does not surface that command tag. A statement in the
        // same transaction fails with 25P02 instead. On failure SQLx rolls
        // back on drop, and no COMMIT has been sent.
        sqlx::query("SELECT 1")
            .execute(&mut *transaction)
            .await
            .map_err(|_| TransactionError::CommitFailed)?;

        transaction.commit().await.map_err(map_commit_error)?;

        Ok(())
    }

    async fn rollback(self) -> Result<(), TransactionError> {
        drop(self.products);
        drop(self.stocks);
        drop(self.orders);

        let mutex =
            Arc::try_unwrap(self.transaction).map_err(|_| TransactionError::RollbackFailed)?;

        let transaction = mutex.into_inner();

        transaction
            .rollback()
            .await
            .map_err(|_| TransactionError::RollbackFailed)?;

        Ok(())
    }
}
