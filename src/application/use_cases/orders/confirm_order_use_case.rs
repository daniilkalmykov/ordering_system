use super::RetryableOrderAction;

use crate::{
    Database, OrderId, OrderReader, OrderRepository, Pending, ProductId, RepositoryError,
    StockError, StockReader, StockRepository, TransactionError, UnitOfWork,
};

pub struct ConfirmOrderUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> ConfirmOrderUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(&mut self, command: ConfirmOrderCommand) -> Result<(), ConfirmOrderError> {
        self.execute_with_retry(command.order_id).await
    }
}

impl<'a, D: Database> RetryableOrderAction for ConfirmOrderUseCase<'a, D> {
    type Error = ConfirmOrderError;

    const OPERATION: &'static str = "confirm_order";

    async fn execute_once(&mut self, order_id: OrderId) -> Result<(), Self::Error> {
        let mut transaction = self.database.begin().await?;

        let order = transaction
            .orders()
            .find_by_id::<Pending>(order_id)
            .await?
            .ok_or(ConfirmOrderError::OrderNotPendingOrNotFound(order_id))?;

        for item in super::items_in_stock_order(order.items()) {
            let product_id = *item.id();

            let mut stock = transaction
                .stocks()
                .find_by_product_id(product_id)
                .await?
                .ok_or(ConfirmOrderError::StockNotFound(product_id))?;

            stock
                .reserve(item.quantity())
                .map_err(|e| ConfirmOrderError::Stock(product_id, e))?;

            transaction.stocks().update(stock).await?;
        }

        transaction.orders().update(order.confirm()).await?;

        transaction.commit().await?;

        Ok(())
    }

    fn is_conflict(err: &Self::Error) -> bool {
        matches!(
            err,
            ConfirmOrderError::Repository(RepositoryError::Conflict)
                | ConfirmOrderError::Transaction(TransactionError::Conflict)
        )
    }
}

pub struct ConfirmOrderCommand {
    pub order_id: OrderId,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfirmOrderError {
    OrderNotPendingOrNotFound(OrderId),
    StockNotFound(ProductId),
    Stock(ProductId, StockError),
    Repository(RepositoryError),
    Transaction(TransactionError),
}

impl From<RepositoryError> for ConfirmOrderError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<TransactionError> for ConfirmOrderError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
