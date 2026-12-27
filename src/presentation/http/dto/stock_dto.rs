use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CreateStockCommand, ProductId, Stock};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateStockRequest {
    pub product_id: Uuid,
    pub initial_quantity: u32,
}

impl From<CreateStockRequest> for CreateStockCommand {
    fn from(value: CreateStockRequest) -> Self {
        Self {
            product_id: ProductId::from_uuid(value.product_id),
            initial_quantity: value.initial_quantity,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StockResponse {
    pub product_id: Uuid,
    pub available: u32,
    pub reserved: u32,
}

impl From<Stock> for StockResponse {
    fn from(value: Stock) -> Self {
        Self {
            product_id: *value.product_id().as_uuid(),
            available: value.available(),
            reserved: value.reserved(),
        }
    }
}
