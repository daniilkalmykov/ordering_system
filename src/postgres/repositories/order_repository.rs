use crate::{
    CreationKeyClaim, IdempotencyKey, Order, OrderCreationKeys, OrderId, OrderItem, OrderReader,
    OrderRepository, Pending, PostgresSession, ProductId, RepositoryError, Status, map_sqlx_error,
};
use async_trait::async_trait;
use rust_decimal::Decimal;
use sqlx::{Connection, PgConnection, postgres::PgQueryResult};
use uuid::Uuid;

use super::OrderItemRow;

pub struct PostgresOrderRepository {
    session: PostgresSession,
}

impl PostgresOrderRepository {
    pub fn new(session: PostgresSession) -> Self {
        Self { session }
    }

    async fn insert_order<T: Status>(
        &self,
        order: &Order<T>,
        connection: &mut PgConnection,
    ) -> Result<PgQueryResult, RepositoryError> {
        let result = sqlx::query::<_>(
            "INSERT INTO orders (id, status)
            VALUES ($1, $2)
            ON CONFLICT (id) DO NOTHING",
        )
        .bind(*order.id().as_uuid())
        .bind(T::NAME)
        .execute(&mut *connection)
        .await
        .map_err(map_sqlx_error)?;

        Ok(result)
    }

    async fn insert_order_item<T: Status>(
        &self,
        order: &Order<T>,
        connection: &mut PgConnection,
    ) -> Result<(), RepositoryError> {
        for (position, item) in order.items().iter().enumerate() {
            let result = sqlx::query::<_>(
                "INSERT INTO order_items (
                    order_id,
                    product_id,
                    quantity,
                    unit_price,
                    position
                )
                VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(*order.id().as_uuid())
            .bind(*item.id().as_uuid())
            .bind(i64::from(item.quantity()))
            .bind(Decimal::from(item.unit_price().as_minor_units()))
            .bind(i64::try_from(position).map_err(|_| RepositoryError::InvalidData)?)
            .execute(&mut *connection)
            .await
            .map_err(map_sqlx_error)?;

            if result.rows_affected() == 0 {
                return Err(RepositoryError::AlreadyExists);
            }
        }

        Ok(())
    }
}

#[async_trait]
impl OrderReader for PostgresOrderRepository {
    async fn find_by_id<T: Status>(
        &self,
        id: OrderId,
    ) -> Result<Option<Order<T>>, RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let rows = sqlx::query_as::<_, OrderItemRow>(
            "SELECT
                i.product_id,
                i.quantity,
                i.unit_price
            FROM orders o
            LEFT JOIN order_items i ON i.order_id = o.id
            WHERE o.id = $1 AND o.status = $2
            ORDER BY i.position",
        )
        .bind(*id.as_uuid())
        .bind(T::NAME)
        .fetch_all(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        if rows.is_empty() {
            return Ok(None);
        }

        let items = rows
            .into_iter()
            .map(OrderItem::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        let order =
            Order::<T>::restore(id, items, T::NAME).map_err(|_| RepositoryError::InvalidData)?;

        Ok(Some(order))
    }
}

#[async_trait]
impl OrderRepository for PostgresOrderRepository {
    async fn insert(&mut self, order: Order<Pending>) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let mut transaction = connection
            .connection()
            .begin()
            .await
            .map_err(map_sqlx_error)?;

        let result = self.insert_order(&order, &mut transaction).await?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::AlreadyExists);
        }

        self.insert_order_item(&order, &mut transaction).await?;

        transaction.commit().await.map_err(map_sqlx_error)?;
        Ok(())
    }

    async fn update<T: Status>(&mut self, order: Order<T>) -> Result<(), RepositoryError> {
        let mut connection = self.session.acquire().await?;

        let mut transaction = connection
            .connection()
            .begin()
            .await
            .map_err(map_sqlx_error)?;

        let result = sqlx::query::<_>(
            "UPDATE orders
            SET status = $1
            WHERE id = $2",
        )
        .bind(T::NAME)
        .bind(*order.id().as_uuid())
        .execute(&mut *transaction)
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound);
        }

        let _ = sqlx::query::<_>(
            "DELETE FROM order_items
            WHERE order_id = $1",
        )
        .bind(*order.id().as_uuid())
        .execute(&mut *transaction)
        .await
        .map_err(map_sqlx_error)?;

        self.insert_order_item(&order, &mut transaction).await?;

        transaction.commit().await.map_err(map_sqlx_error)?;
        Ok(())
    }
}

#[async_trait]
impl OrderCreationKeys for PostgresOrderRepository {
    async fn claim_creation_key(
        &mut self,
        key: &IdempotencyKey,
        items: &[(ProductId, u32)],
        proposed_id: OrderId,
    ) -> Result<CreationKeyClaim, RepositoryError> {
        if !matches!(&self.session, PostgresSession::Transaction(_)) {
            return Err(RepositoryError::StorageFailure);
        }

        let mut connection = self.session.acquire().await?;

        let (ids, quantities): (Vec<Uuid>, Vec<i64>) = items
            .iter()
            .map(|(id, quantity)| (*id.as_uuid(), i64::from(*quantity)))
            .unzip();

        let result = sqlx::query::<_>(
            "INSERT INTO order_creation_keys (
                request_key,
                product_ids,
                quantities,
                order_id
            )
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (request_key) DO NOTHING",
        )
        .bind(key.as_str())
        .bind(&ids)
        .bind(&quantities)
        .bind(*proposed_id.as_uuid())
        .execute(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 1 {
            return Ok(CreationKeyClaim::Claimed);
        }

        let result = sqlx::query_as::<_, (Uuid, bool)>(
            "SELECT
                order_id,
                (product_ids = $2 AND quantities = $3) AS same_items
            FROM order_creation_keys
            WHERE request_key = $1",
        )
        .bind(key.as_str())
        .bind(ids)
        .bind(quantities)
        .fetch_optional(connection.connection())
        .await
        .map_err(map_sqlx_error)?;

        match result {
            Some((id, true)) => Ok(CreationKeyClaim::Replay(OrderId::from_uuid(id))),
            Some((_, false)) => Ok(CreationKeyClaim::Mismatch),
            None => Err(RepositoryError::Conflict),
        }
    }
}
