use rust_decimal::{Decimal, prelude::ToPrimitive};
use uuid::Uuid;

use crate::{Money, Product, ProductId, RepositoryError};

#[derive(sqlx::FromRow)]
pub struct ProductRow {
    pub id: Uuid,
    pub name: String,
    pub price: Decimal,
    pub is_active: bool,
}

impl TryFrom<ProductRow> for Product {
    type Error = RepositoryError;

    fn try_from(value: ProductRow) -> Result<Self, Self::Error> {
        if value.price.fract() != Decimal::ZERO {
            return Err(RepositoryError::InvalidData);
        }

        let price = value.price.to_u64().ok_or(RepositoryError::InvalidData)?;

        Ok(Product::restore(
            ProductId::from_uuid(value.id),
            &value.name,
            Money::new(price),
            value.is_active,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_prices() {
        let prices = [
            Decimal::new(10099, 2),
            Decimal::new(-1, 0),
            Decimal::from(u64::MAX) + Decimal::ONE,
        ];

        for price in prices {
            let row = ProductRow {
                id: Uuid::new_v4(),
                name: "Product".to_owned(),
                price,
                is_active: true,
            };

            assert_eq!(Product::try_from(row), Err(RepositoryError::InvalidData));
        }
    }
}
