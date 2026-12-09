use async_trait::async_trait;

use crate::TransactionError;

use super::UnitOfWork;

#[async_trait]
pub trait Database: Send {
    type Transaction<'a>: UnitOfWork
    where
        Self: 'a;

    async fn begin(&mut self) -> Result<Self::Transaction<'_>, TransactionError>;
}
