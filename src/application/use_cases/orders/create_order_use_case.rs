use crate::{
    Database, Order, OrderError, OrderId, OrderItem, OrderRepository, ProductId, ProductReader,
    RepositoryError, TransactionError, UnitOfWork,
};

pub struct CreateOrderUseCase<'a, D: Database> {
    database: &'a mut D,
}

impl<'a, D: Database> CreateOrderUseCase<'a, D> {
    pub fn new(database: &'a mut D) -> Self {
        Self { database }
    }

    pub async fn execute(
        &mut self,
        command: CreateOrderCommand,
    ) -> Result<OrderId, CreateOrderError> {
        let mut items = Vec::with_capacity(command.items.len());

        let mut transaction = self.database.begin().await?;

        for item in command.items {
            if let Some(product) = transaction.products().find_by_id(item.product_id).await? {
                if !product.is_active() {
                    return Err(CreateOrderError::ProductInactive(*product.id()));
                }

                let order_item = OrderItem::new(item.product_id, item.quantity, *product.price())?;

                items.push(order_item);

                continue;
            }

            return Err(CreateOrderError::ProductNotFound(item.product_id));
        }

        let id = OrderId::new();
        let order = Order::new(id, items)?;

        transaction.orders().insert(order).await?;

        transaction.commit().await?;

        Ok(id)
    }
}

pub struct CreateOrderCommand {
    pub items: Vec<CreateOrderItemCommand>,
}

pub struct CreateOrderItemCommand {
    pub product_id: ProductId,
    pub quantity: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CreateOrderError {
    Repository(RepositoryError),
    Order(OrderError),
    ProductNotFound(ProductId),
    ProductInactive(ProductId),
    Transaction(TransactionError),
}

impl From<RepositoryError> for CreateOrderError {
    fn from(value: RepositoryError) -> Self {
        Self::Repository(value)
    }
}

impl From<OrderError> for CreateOrderError {
    fn from(value: OrderError) -> Self {
        Self::Order(value)
    }
}

impl From<TransactionError> for CreateOrderError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
