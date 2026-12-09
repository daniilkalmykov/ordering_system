use std::collections::{HashMap, hash_map::Entry};

use async_trait::async_trait;

use crate::{
    Order, OrderId, OrderReader, OrderRepository, Pending, RepositoryError, Status,
    infrastructure::order_record::OrderRecord,
};

#[derive(Default, Clone)]
pub struct InMemoryOrderRepository {
    items: HashMap<OrderId, OrderRecord>,
}

impl InMemoryOrderRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl OrderReader for InMemoryOrderRepository {
    async fn find_by_id<T: Status>(
        &self,
        id: OrderId,
    ) -> Result<Option<Order<T>>, RepositoryError> {
        let record = match self.items.get(&id) {
            Some(record) => record,
            None => {
                return Ok(None);
            }
        };

        if record.state() != T::NAME {
            return Ok(None);
        }

        match Order::<T>::try_from(record.clone()) {
            Ok(order) => {
                return Ok(Some(order));
            }
            Err(_) => {
                return Err(RepositoryError::InvalidData);
            }
        }
    }
}

#[async_trait]
impl OrderRepository for InMemoryOrderRepository {
    async fn insert(&mut self, order: Order<Pending>) -> Result<(), RepositoryError> {
        if let Entry::Vacant(entry) = self.items.entry(*order.id()) {
            entry.insert(OrderRecord::from(order));

            return Ok(());
        }

        Err(RepositoryError::AlreadyExists)
    }

    async fn update<T: Status>(&mut self, order: Order<T>) -> Result<(), RepositoryError> {
        if let Some(found_record) = self.items.get_mut(order.id()) {
            *found_record = OrderRecord::from(order);

            return Ok(());
        }

        Err(RepositoryError::NotFound)
    }
}
