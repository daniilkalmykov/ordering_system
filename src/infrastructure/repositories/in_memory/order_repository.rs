use std::collections::{HashMap, hash_map::Entry};

use async_trait::async_trait;

use crate::{
    CreationKeyClaim::{self, Replay},
    IdempotencyKey, Order, OrderCreationKeys, OrderId, OrderReader, OrderRepository, Pending,
    ProductId, RepositoryError, Status,
    infrastructure::order_record::OrderRecord,
};

#[derive(Default, Clone)]
pub struct InMemoryOrderRepository {
    items: HashMap<OrderId, OrderRecord>,
    keys: HashMap<IdempotencyKey, CreationRecord>,
}

impl InMemoryOrderRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn creation_keys_are_valid(&self) -> bool {
        self.keys
            .values()
            .all(|record| self.items.contains_key(&record.order_id))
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

#[async_trait]
impl OrderCreationKeys for InMemoryOrderRepository {
    async fn claim_creation_key(
        &mut self,
        key: &IdempotencyKey,
        items: &[(ProductId, u32)],
        proposed_id: OrderId,
    ) -> Result<CreationKeyClaim, RepositoryError> {
        match self.keys.entry(key.clone()) {
            Entry::Occupied(occupied_entry) => {
                let record = occupied_entry.get();

                if record.items == items {
                    Ok(Replay(record.order_id))
                } else {
                    Ok(CreationKeyClaim::Mismatch)
                }
            }
            Entry::Vacant(vacant_entry) => {
                vacant_entry.insert(CreationRecord {
                    items: Vec::from(items),
                    order_id: proposed_id,
                });

                Ok(CreationKeyClaim::Claimed)
            }
        }
    }
}

#[derive(Clone)]
struct CreationRecord {
    items: Vec<(ProductId, u32)>,
    order_id: OrderId,
}
