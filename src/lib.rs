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

pub use application::CancelOrderCommand;
pub use application::CancelOrderError;
pub use application::CancelOrderUseCase;
pub use application::CompleteOrderCommand;
pub use application::CompleteOrderError;
pub use application::CompleteOrderUseCase;
pub use application::ConfirmOrderCommand;
pub use application::ConfirmOrderError;
pub use application::ConfirmOrderUseCase;
pub use application::CreateOrderCommand;
pub use application::CreateOrderError;
pub use application::CreateOrderItemCommand;
pub use application::CreateOrderUseCase;
pub use application::CreateProductCommand;
pub use application::CreateProductError;
pub use application::CreateProductUseCase;
pub use application::CreateStockCommand;
pub use application::CreateStockError;
pub use application::CreateStockUseCase;
pub use application::CreationKeyClaim;
pub use application::Database;
pub use application::GetProductError;
pub use application::GetProductUseCase;
pub use application::GetStockError;
pub use application::GetStockUseCase;
pub use application::IdempotencyKey;
pub use application::IdempotencyKeyError;
pub use application::ListProductsError;
pub use application::ListProductsUseCase;
pub use application::OrderCreationKeys;
pub use application::OrderReader;
pub use application::OrderRepository;
pub use application::ProductReader;
pub use application::ProductRepository;
pub use application::ReadDatabase;
pub use application::RepositoryError;
pub use application::StockReader;
pub use application::StockRepository;
pub use application::TransactionError;
pub use application::UnitOfWork;

mod infrastructure;

pub use infrastructure::InMemoryDatabase;
pub use infrastructure::InMemoryOrderRepository;
pub use infrastructure::InMemoryProductRepository;
pub use infrastructure::InMemoryStockRepository;
pub use infrastructure::InMemoryUnitOfWork;

mod postgres;

pub use postgres::PostgresDatabase;
pub use postgres::PostgresOrderRepository;
pub use postgres::PostgresProductRepository;
pub use postgres::PostgresSession;
pub use postgres::PostgresStockRepository;
pub use postgres::PostgresUnitOfWork;
pub(crate) use postgres::SharedTransaction;
pub(crate) use postgres::map_commit_error;
pub(crate) use postgres::map_sqlx_error;

mod presentation;

pub use presentation::ApiError;
pub use presentation::AppState;
pub use presentation::build_router;
pub use presentation::run_server;

mod config;

pub use config::Config;
pub use config::LogLevel;

mod config_error;
pub use config_error::ConfigError;
