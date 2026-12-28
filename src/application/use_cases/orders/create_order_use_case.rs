use std::time::Duration;

use crate::{
    CreationKeyClaim, Database, IdempotencyKey, Order, OrderCreationKeys, OrderError, OrderId,
    OrderItem, OrderRepository, ProductId, ProductReader, RepositoryError, TransactionError,
    UnitOfWork,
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
        self.execute_once(&command, None).await
    }

    pub async fn execute_with_key(
        &mut self,
        command: CreateOrderCommand,
        key: &IdempotencyKey,
    ) -> Result<OrderId, CreateOrderError> {
        let requested_items: Vec<(ProductId, u32)> = command
            .items
            .iter()
            .map(|item| (item.product_id, item.quantity))
            .collect();

        let input = CreationKeyInput {
            key,
            items: requested_items,
        };

        for (index, delay_ms) in super::retry::RETRY_DELAYS_MS.into_iter().enumerate() {
            match self.execute_once(&command, Some(&input)).await {
                Err(err) if Self::is_conflict(&err) => {
                    tracing::warn!(
                        operation = "create_order",
                        attempt = index + 1,
                        delay_ms = delay_ms,
                        "Transaction conflict, retrying"
                    );
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                result => return result,
            }
        }

        let result = self.execute_once(&command, Some(&input)).await;

        if result.as_ref().is_err_and(Self::is_conflict) {
            tracing::warn!(
                operation = "create_order",
                attempt = super::retry::RETRY_DELAYS_MS.len() + 1,
                "Transaction conflict, retries exhausted"
            );
        }

        result
    }

    async fn execute_once(
        &mut self,
        command: &CreateOrderCommand,
        input: Option<&CreationKeyInput<'_>>,
    ) -> Result<OrderId, CreateOrderError> {
        let mut transaction = self.database.begin().await?;

        let proposed_id = OrderId::new();

        if let Some(input) = input {
            match transaction
                .orders()
                .claim_creation_key(input.key, &input.items, proposed_id)
                .await?
            {
                CreationKeyClaim::Replay(order_id) => return Ok(order_id),
                CreationKeyClaim::Mismatch => {
                    return Err(CreateOrderError::IdempotencyKeyReused);
                }
                CreationKeyClaim::Claimed => {}
            }
        }

        let mut items = Vec::with_capacity(command.items.len());

        for item in &command.items {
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

        let order = Order::new(proposed_id, items)?;

        transaction.orders().insert(order).await?;

        transaction.commit().await?;

        Ok(proposed_id)
    }

    fn is_conflict(err: &CreateOrderError) -> bool {
        matches!(
            err,
            CreateOrderError::Repository(RepositoryError::Conflict)
                | CreateOrderError::Transaction(TransactionError::Conflict)
        )
    }
}

struct CreationKeyInput<'a> {
    key: &'a IdempotencyKey,
    items: Vec<(ProductId, u32)>,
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
    IdempotencyKeyReused,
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
