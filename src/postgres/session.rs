use std::sync::Arc;

use sqlx::{PgConnection, PgPool, Postgres, Transaction, pool::PoolConnection};
use tokio::sync::{Mutex, MutexGuard};

use crate::RepositoryError;

pub type SharedTransaction = Arc<Mutex<Transaction<'static, Postgres>>>;

#[derive(Clone)]
pub enum PostgresSession {
    Pool(PgPool),
    Transaction(SharedTransaction),
}

impl PostgresSession {
    pub(crate) async fn acquire(&self) -> Result<PostgresConnection<'_>, RepositoryError> {
        match self {
            Self::Pool(pool) => {
                let connection = pool
                    .acquire()
                    .await
                    .map_err(|_| RepositoryError::StorageFailure)?;

                Ok(PostgresConnection::Pool(connection))
            }

            Self::Transaction(transaction) => {
                Ok(PostgresConnection::Transaction(transaction.lock().await))
            }
        }
    }
}

pub enum PostgresConnection<'a> {
    Pool(PoolConnection<Postgres>),
    Transaction(MutexGuard<'a, Transaction<'static, Postgres>>),
}

impl PostgresConnection<'_> {
    pub(crate) fn connection(&mut self) -> &mut PgConnection {
        match self {
            Self::Pool(connection) => &mut **connection,
            Self::Transaction(transaction) => &mut ***transaction,
        }
    }
}
