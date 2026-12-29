use axum::{
    extract::rejection::{JsonRejection, PathRejection},
    http::StatusCode,
};

use super::ApiError;

use crate::{
    CancelOrderError, CompleteOrderError, ConfirmOrderError, CreateOrderError, CreateProductError,
    CreateStockError, GetProductError, GetStockError, IdempotencyKeyError, ListProductsError,
    OrderError, RepositoryError, StockError, TransactionError,
};

impl From<RepositoryError> for ApiError {
    fn from(value: RepositoryError) -> Self {
        match value {
            RepositoryError::NotFound => Self::InternalServerError,
            RepositoryError::AlreadyExists => Self::AlreadyExists,
            RepositoryError::Conflict => Self::Conflict,
            RepositoryError::StorageFailure => Self::ServiceUnavailable,
            RepositoryError::InvalidData => Self::InternalServerError,
        }
    }
}

impl From<TransactionError> for ApiError {
    fn from(value: TransactionError) -> Self {
        match value {
            TransactionError::BeginFailed => Self::ServiceUnavailable,
            TransactionError::CommitFailed => Self::InternalServerError,
            TransactionError::RollbackFailed => Self::InternalServerError,
            TransactionError::Conflict => Self::Conflict,
            TransactionError::CommitOutcomeUnknown => Self::CommitOutcomeUnknown,
        }
    }
}

impl From<StockError> for ApiError {
    fn from(value: StockError) -> Self {
        match value {
            StockError::InsufficientStock => Self::InsufficientStock,
            StockError::InsufficientReserved => Self::InsufficientReserved,
            StockError::NoneQuantity => Self::ZeroQuantity,
            StockError::Overflow => Self::InternalServerError,
        }
    }
}

impl From<OrderError> for ApiError {
    fn from(value: OrderError) -> Self {
        match value {
            OrderError::ZeroItemsPicked => Self::EmptyOrder,
            OrderError::ZeroQuantity => Self::ZeroQuantity,
            OrderError::DuplicateItems => Self::DuplicateItems,
            OrderError::MaxMoneyReached => Self::MoneyOverflow,
            OrderError::StatusMismatch => Self::InternalServerError,
        }
    }
}

impl From<CreateProductError> for ApiError {
    fn from(value: CreateProductError) -> Self {
        match value {
            CreateProductError::Repository(repository_error) => repository_error.into(),
            CreateProductError::Transaction(transaction_error) => transaction_error.into(),
            CreateProductError::InvalidProductName => Self::InvalidProductName,
        }
    }
}

impl From<GetProductError> for ApiError {
    fn from(value: GetProductError) -> Self {
        match value {
            GetProductError::Repository(repository_error) => repository_error.into(),
        }
    }
}

impl From<ListProductsError> for ApiError {
    fn from(value: ListProductsError) -> Self {
        match value {
            ListProductsError::Repository(repository_error) => repository_error.into(),
        }
    }
}

impl From<CreateStockError> for ApiError {
    fn from(value: CreateStockError) -> Self {
        match value {
            CreateStockError::Repository(repository_error) => repository_error.into(),
            CreateStockError::ProductNotFound(_) => Self::ProductNotFound,
            CreateStockError::Transaction(transaction_error) => transaction_error.into(),
        }
    }
}

impl From<GetStockError> for ApiError {
    fn from(value: GetStockError) -> Self {
        match value {
            GetStockError::Repository(repository_error) => repository_error.into(),
        }
    }
}

impl From<CreateOrderError> for ApiError {
    fn from(value: CreateOrderError) -> Self {
        match value {
            CreateOrderError::Repository(repository_error) => repository_error.into(),
            CreateOrderError::Order(order_error) => order_error.into(),
            CreateOrderError::ProductNotFound(_) => Self::ProductNotFound,
            CreateOrderError::ProductInactive(_) => Self::ProductInactive,
            CreateOrderError::Transaction(transaction_error) => transaction_error.into(),
            CreateOrderError::IdempotencyKeyReused => Self::IdempotencyKeyReused,
        }
    }
}

impl From<ConfirmOrderError> for ApiError {
    fn from(value: ConfirmOrderError) -> Self {
        match value {
            ConfirmOrderError::OrderNotPendingOrNotFound(_) => Self::OrderNotPendingOrNotFound,
            ConfirmOrderError::StockNotFound(_) => Self::StockNotFound,
            ConfirmOrderError::Stock(_, stock_error) => stock_error.into(),
            ConfirmOrderError::Repository(repository_error) => repository_error.into(),
            ConfirmOrderError::Transaction(transaction_error) => transaction_error.into(),
        }
    }
}

impl From<CancelOrderError> for ApiError {
    fn from(value: CancelOrderError) -> Self {
        match value {
            CancelOrderError::OrderNotCancellableOrNotFound(_) => {
                Self::OrderNotCancellableOrNotFound
            }
            CancelOrderError::StockNotFound(_) => Self::StockNotFound,
            CancelOrderError::Stock(_, stock_error) => stock_error.into(),
            CancelOrderError::Repository(repository_error) => repository_error.into(),
            CancelOrderError::Transaction(transaction_error) => transaction_error.into(),
        }
    }
}

impl From<CompleteOrderError> for ApiError {
    fn from(value: CompleteOrderError) -> Self {
        match value {
            CompleteOrderError::OrderNotConfirmedOrNotFound(_) => Self::OrderNotConfirmedOrNotFound,
            CompleteOrderError::StockNotFound(_) => Self::StockNotFound,
            CompleteOrderError::Stock(_, stock_error) => stock_error.into(),
            CompleteOrderError::Repository(repository_error) => repository_error.into(),
            CompleteOrderError::Transaction(transaction_error) => transaction_error.into(),
        }
    }
}

impl From<PathRejection> for ApiError {
    fn from(error: PathRejection) -> Self {
        match error.status() {
            StatusCode::BAD_REQUEST => Self::InvalidRequest,
            _ => Self::InternalServerError,
        }
    }
}

impl From<JsonRejection> for ApiError {
    fn from(error: JsonRejection) -> Self {
        match error.status() {
            StatusCode::BAD_REQUEST => Self::InvalidRequest,
            StatusCode::UNPROCESSABLE_ENTITY => Self::InvalidJsonData,
            StatusCode::UNSUPPORTED_MEDIA_TYPE => Self::UnsupportedMediaType,
            StatusCode::PAYLOAD_TOO_LARGE => Self::PayloadTooLarge,
            _ => Self::InternalServerError,
        }
    }
}

impl From<IdempotencyKeyError> for ApiError {
    fn from(error: IdempotencyKeyError) -> Self {
        match error {
            IdempotencyKeyError::Empty => ApiError::InvalidRequest,
            IdempotencyKeyError::TooLong => ApiError::InvalidRequest,
        }
    }
}
