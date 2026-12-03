use crate::{Order, OrderError, OrderId, OrderItem, Status};

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct OrderRecord {
    id: OrderId,
    items: Vec<OrderItem>,
    state: &'static str,
}

impl OrderRecord {
    pub fn state(&self) -> &str {
        self.state
    }
}

impl<State: Status> From<Order<State>> for OrderRecord {
    fn from(value: Order<State>) -> Self {
        let (id, items) = value.into_parts();

        Self {
            id,
            items,
            state: State::NAME,
        }
    }
}

impl<State: Status> TryFrom<OrderRecord> for Order<State> {
    type Error = OrderError;

    fn try_from(value: OrderRecord) -> Result<Self, Self::Error> {
        Order::restore(value.id, value.items, value.state)
    }
}
