mod app_state;
pub use app_state::AppState;

mod router;
pub use router::build_router;

mod server;
pub use server::run_server;

mod handlers;

pub(crate) use handlers::cancel_order;
pub(crate) use handlers::complete_order;
pub(crate) use handlers::confirm_order;
pub(crate) use handlers::create_order;
pub(crate) use handlers::create_product;
pub(crate) use handlers::create_stock;
pub(crate) use handlers::get_all_products;
pub(crate) use handlers::get_product;
pub(crate) use handlers::get_stock;
pub(crate) use handlers::health;
pub(crate) use handlers::ready;

mod dto;

use dto::CreateOrderRequest;
use dto::CreateOrderResponse;
use dto::CreateProductRequest;
use dto::CreateProductResponse;
use dto::CreateStockRequest;
use dto::ProductResponse;
use dto::StockResponse;

mod errors;
pub use errors::ApiError;

mod request_logging;
