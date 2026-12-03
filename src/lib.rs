mod domain;

pub use domain::Cancelled;
pub use domain::Completed;
pub use domain::Confirmed;
pub use domain::Money;
pub use domain::Order;
pub use domain::OrderError;
pub use domain::OrderId;
pub use domain::OrderItem;
pub use domain::Pending;
pub use domain::Product;
pub use domain::ProductId;
pub use domain::Status;
pub use domain::Stock;
pub use domain::StockError;

mod application;

pub use application::OrderRepository;
pub use application::ProductRepository;
pub use application::RepositoryError;
pub use application::StockRepository;

mod infrastructure;

pub use infrastructure::InMemoryOrderRepository;
pub use infrastructure::InMemoryProductRepository;
pub use infrastructure::InMemoryStockRepository;
