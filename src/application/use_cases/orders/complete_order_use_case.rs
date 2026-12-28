use super::RetryableOrderAction;

use crate::{
    Confirmed, Database, OrderId, OrderReader, OrderRepository, ProductId, RepositoryError,
    StockError, StockReader, StockRepository, TransactionError, UnitOfWork,
};

pub struct CompleteOrderUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> CompleteOrderUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(
        &mut self,
        command: CompleteOrderCommand,
    ) -> Result<(), CompleteOrderError> {
        self.execute_with_retry(command.order_id).await
    }
}

impl<'a, D: Database> RetryableOrderAction for CompleteOrderUseCase<'a, D> {
    type Error = CompleteOrderError;

    const OPERATION: &'static str = "complete_order";

    async fn execute_once(&mut self, order_id: OrderId) -> Result<(), Self::Error> {
        let mut transaction = self.database.begin().await?;

        let order = transaction
            .orders()
            .find_by_id::<Confirmed>(order_id)
            .await?
            .ok_or(CompleteOrderError::OrderNotConfirmedOrNotFound(order_id))?;

        for item in super::items_in_stock_order(order.items()) {
            let product_id = *item.id();

            let mut stock = transaction
                .stocks()
                .find_by_product_id(product_id)
                .await?
                .ok_or(CompleteOrderError::StockNotFound(product_id))?;

            stock
                .consume_reserved(item.quantity())
                .map_err(|e| CompleteOrderError::Stock(product_id, e))?;

            transaction.stocks().update(stock).await?;
        }

        transaction.orders().update(order.complete()).await?;

        transaction.commit().await?;

        Ok(())
    }

    fn is_conflict(err: &Self::Error) -> bool {
        matches!(
            err,
            CompleteOrderError::Repository(RepositoryError::Conflict)
                | CompleteOrderError::Transaction(TransactionError::Conflict)
        )
    }
}

pub struct CompleteOrderCommand {
    pub order_id: OrderId,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CompleteOrderError {
    OrderNotConfirmedOrNotFound(OrderId),
    StockNotFound(ProductId),
    Stock(ProductId, StockError),
    Repository(RepositoryError),
    Transaction(TransactionError),
}

impl From<RepositoryError> for CompleteOrderError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<TransactionError> for CompleteOrderError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
