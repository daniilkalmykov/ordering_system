use uuid::Uuid;

use crate::{ProductId, RepositoryError, Stock};

#[derive(sqlx::FromRow)]
pub struct StockRow {
    pub product_id: Uuid,
    pub available: i64,
    pub reserved: i64,
}

impl TryFrom<StockRow> for Stock {
    type Error = RepositoryError;

    fn try_from(value: StockRow) -> Result<Self, Self::Error> {
        let product_id = ProductId::from_uuid(value.product_id);
        let available = u32::try_from(value.available).map_err(|_| RepositoryError::InvalidData)?;
        let reserved = u32::try_from(value.reserved).map_err(|_| RepositoryError::InvalidData)?;

        Ok(Self::restore(product_id, available, reserved)
            .map_err(|_| RepositoryError::InvalidData)?)
    }
}
