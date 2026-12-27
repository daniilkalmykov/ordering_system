mod create_order_use_case;

pub use create_order_use_case::CreateOrderCommand;
pub use create_order_use_case::CreateOrderError;
pub use create_order_use_case::CreateOrderItemCommand;
pub use create_order_use_case::CreateOrderUseCase;

mod confirm_order_use_case;

pub use confirm_order_use_case::ConfirmOrderCommand;
pub use confirm_order_use_case::ConfirmOrderError;
pub use confirm_order_use_case::ConfirmOrderUseCase;

mod cancel_order_use_case;

pub use cancel_order_use_case::CancelOrderCommand;
pub use cancel_order_use_case::CancelOrderError;
pub use cancel_order_use_case::CancelOrderUseCase;

mod complete_order_use_case;

pub use complete_order_use_case::CompleteOrderCommand;
pub use complete_order_use_case::CompleteOrderError;
pub use complete_order_use_case::CompleteOrderUseCase;

mod retry;
use retry::RetryableOrderAction;

use crate::OrderItem;

fn items_in_stock_order(items: &[OrderItem]) -> Vec<&OrderItem> {
    let mut sorted: Vec<_> = items.iter().collect();

    sorted.sort_unstable_by_key(|item| *item.id().as_uuid());
    sorted
}
