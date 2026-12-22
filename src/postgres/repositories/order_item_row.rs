use rust_decimal::{Decimal, prelude::ToPrimitive};
use uuid::Uuid;

use crate::{Money, OrderItem, ProductId, RepositoryError};

#[derive(sqlx::FromRow)]
pub struct OrderItemRow {
    pub product_id: Option<Uuid>,
    pub quantity: Option<i64>,
    pub unit_price: Option<Decimal>,
}

impl TryFrom<OrderItemRow> for OrderItem {
    type Error = RepositoryError;

    fn try_from(value: OrderItemRow) -> Result<Self, Self::Error> {
        let product_id = match value.product_id {
            Some(id) => ProductId::from_uuid(id),
            None => return Err(RepositoryError::InvalidData),
        };

        let quantity = match value.quantity {
            Some(quantity) => u32::try_from(quantity).map_err(|_| RepositoryError::InvalidData)?,
            None => return Err(RepositoryError::InvalidData),
        };

        let unit_price = match value.unit_price {
            Some(unit_price) => {
                if unit_price.fract() != Decimal::ZERO {
                    return Err(RepositoryError::InvalidData);
                }

                Money::new(unit_price.to_u64().ok_or(RepositoryError::InvalidData)?)
            }
            None => return Err(RepositoryError::InvalidData),
        };

        Ok(
            Self::new(product_id, quantity, unit_price)
                .map_err(|_| RepositoryError::InvalidData)?,
        )
    }
}
