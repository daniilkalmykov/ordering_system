use crate::{
    Confirmed, Database, OrderId, OrderReader, OrderRepository, Pending, ProductId,
    RepositoryError, StockError, StockReader, StockRepository, TransactionError, UnitOfWork,
};

pub struct CancelOrderUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> CancelOrderUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(&mut self, command: CancelOrderCommand) -> Result<(), CancelOrderError> {
        let order_id = command.order_id;

        let mut transaction = self.database.begin().await?;

        let (cancelled_order, requires_stock_release) =
            if let Some(order) = transaction.orders().find_by_id::<Pending>(order_id).await? {
                (order.cancel(), false)
            } else if let Some(order) = transaction
                .orders()
                .find_by_id::<Confirmed>(order_id)
                .await?
            {
                (order.cancel(), true)
            } else {
                return Err(CancelOrderError::OrderNotCancellableOrNotFound(order_id));
            };

        if requires_stock_release {
            for item in cancelled_order.items() {
                let product_id = *item.id();

                let mut stock = transaction
                    .stocks()
                    .find_by_product_id(product_id)
                    .await?
                    .ok_or(CancelOrderError::StockNotFound(product_id))?;

                stock
                    .release(item.quantity())
                    .map_err(|e| CancelOrderError::Stock(product_id, e))?;

                transaction.stocks().update(stock).await?;
            }
        }

        transaction.orders().update(cancelled_order).await?;
        transaction.commit().await?;

        Ok(())
    }
}

pub struct CancelOrderCommand {
    pub order_id: OrderId,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CancelOrderError {
    OrderNotCancellableOrNotFound(OrderId),
    StockNotFound(ProductId),
    Stock(ProductId, StockError),
    Repository(RepositoryError),
    Transaction(TransactionError),
}

impl From<RepositoryError> for CancelOrderError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<TransactionError> for CancelOrderError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
