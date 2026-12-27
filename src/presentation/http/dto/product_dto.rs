use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CreateProductCommand, Money, Product, ProductId};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProductRequest {
    pub name: String,
    pub price: u64,
}

impl From<CreateProductRequest> for CreateProductCommand {
    fn from(value: CreateProductRequest) -> Self {
        Self {
            name: value.name,
            price: Money::new(value.price),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CreateProductResponse {
    pub id: Uuid,
}

impl From<ProductId> for CreateProductResponse {
    fn from(value: ProductId) -> Self {
        Self {
            id: *value.as_uuid(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProductResponse {
    pub id: Uuid,
    pub name: String,
    pub price: u64,
    pub is_active: bool,
}

impl From<Product> for ProductResponse {
    fn from(value: Product) -> Self {
        let (id, name, price, is_active) = value.into_parts();
        Self {
            id: *id.as_uuid(),
            name,
            price: price.as_minor_units(),
            is_active,
        }
    }
}
