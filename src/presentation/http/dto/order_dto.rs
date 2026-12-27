use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CreateOrderCommand, CreateOrderItemCommand, OrderId, ProductId};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateOrderItemRequest {
    pub product_id: Uuid,
    pub quantity: u32,
}

impl From<CreateOrderItemRequest> for CreateOrderItemCommand {
    fn from(value: CreateOrderItemRequest) -> Self {
        Self {
            product_id: ProductId::from_uuid(value.product_id),
            quantity: value.quantity,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateOrderRequest {
    pub items: Vec<CreateOrderItemRequest>,
}

impl From<CreateOrderRequest> for CreateOrderCommand {
    fn from(value: CreateOrderRequest) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CreateOrderResponse {
    pub id: Uuid,
}

impl From<OrderId> for CreateOrderResponse {
    fn from(value: OrderId) -> Self {
        Self {
            id: *value.as_uuid(),
        }
    }
}
