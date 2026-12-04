use crate::{
    Order, OrderError, OrderId, OrderItem, OrderRepository, ProductId, ProductRepository,
    RepositoryError,
};

pub struct CreateOrderUseCase<'a, O: OrderRepository, P: ProductRepository> {
    order_repository: &'a mut O,
    product_repository: &'a P,
}

impl<'a, O: OrderRepository, P: ProductRepository> CreateOrderUseCase<'a, O, P> {
    pub fn new(order_repository: &'a mut O, product_repository: &'a P) -> Self {
        Self {
            order_repository,
            product_repository,
        }
    }

    pub async fn execute(
        &mut self,
        command: CreateOrderCommand,
    ) -> Result<OrderId, CreateOrderError> {
        let mut items = Vec::with_capacity(command.items.len());

        for item in command.items {
            if let Some(product) = self.product_repository.find_by_id(item.product_id).await? {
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

        self.order_repository.insert(order).await?;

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
