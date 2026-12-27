use uuid::Uuid;

use crate::Money;

#[derive(Clone, Debug, PartialEq)]
pub struct Product {
    id: ProductId,
    name: String,
    price: Money,
    is_active: bool,
}

impl Product {
    pub fn new(id: ProductId, name: impl Into<String>, price: Money) -> Self {
        Self {
            id,
            name: name.into(),
            price,
            is_active: true,
        }
    }

    pub fn restore(id: ProductId, name: impl Into<String>, price: Money, is_active: bool) -> Self {
        Self {
            id,
            name: name.into(),
            price,
            is_active,
        }
    }

    pub fn id(&self) -> &ProductId {
        &self.id
    }

    pub fn price(&self) -> &Money {
        &self.price
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_active(&self) -> bool {
        self.is_active
    }

    pub fn activate(&mut self) {
        self.is_active = true;
    }

    pub fn deactivate(&mut self) {
        self.is_active = false;
    }

    pub(crate) fn into_parts(self) -> (ProductId, String, Money, bool) {
        (self.id, self.name, self.price, self.is_active)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductId(Uuid);

impl ProductId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }
}

impl Default for ProductId {
    fn default() -> Self {
        Self::new()
    }
}
