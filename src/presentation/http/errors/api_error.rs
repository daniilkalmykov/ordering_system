use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

use super::ErrorResponse;

#[derive(Debug, PartialEq, Eq)]
pub enum ApiError {
    ProductNotFound,
    ProductInactive,
    StockNotFound,
    OrderNotPendingOrNotFound,
    OrderNotConfirmedOrNotFound,
    OrderNotCancellableOrNotFound,

    InsufficientStock,
    InsufficientReserved,

    EmptyOrder,
    ZeroQuantity,
    DuplicateItems,
    MoneyOverflow,

    AlreadyExists,
    Conflict,
    IdempotencyKeyReused,

    InvalidRequest,
    InvalidJsonData,
    UnsupportedMediaType,
    PayloadTooLarge,
    InternalServerError,
    ServiceUnavailable,
    CommitOutcomeUnknown,
    InvalidProductName,
}

impl ApiError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::ProductNotFound => StatusCode::NOT_FOUND,
            Self::ProductInactive => StatusCode::CONFLICT,
            Self::StockNotFound => StatusCode::NOT_FOUND,
            Self::OrderNotPendingOrNotFound => StatusCode::CONFLICT,
            Self::OrderNotConfirmedOrNotFound => StatusCode::CONFLICT,
            Self::OrderNotCancellableOrNotFound => StatusCode::CONFLICT,
            Self::InsufficientStock => StatusCode::CONFLICT,
            Self::InsufficientReserved => StatusCode::CONFLICT,
            Self::EmptyOrder => StatusCode::UNPROCESSABLE_ENTITY,
            Self::ZeroQuantity => StatusCode::UNPROCESSABLE_ENTITY,
            Self::DuplicateItems => StatusCode::UNPROCESSABLE_ENTITY,
            Self::MoneyOverflow => StatusCode::UNPROCESSABLE_ENTITY,
            Self::AlreadyExists => StatusCode::CONFLICT,
            Self::Conflict => StatusCode::CONFLICT,
            Self::InvalidRequest => StatusCode::BAD_REQUEST,
            Self::InternalServerError => StatusCode::INTERNAL_SERVER_ERROR,
            Self::ServiceUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::CommitOutcomeUnknown => StatusCode::INTERNAL_SERVER_ERROR,
            Self::InvalidJsonData => StatusCode::UNPROCESSABLE_ENTITY,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::IdempotencyKeyReused => StatusCode::CONFLICT,
            Self::InvalidProductName => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::ProductNotFound => "PRODUCT_NOT_FOUND",
            Self::ProductInactive => "PRODUCT_INACTIVE",
            Self::StockNotFound => "STOCK_NOT_FOUND",
            Self::OrderNotPendingOrNotFound => "ORDER_NOT_PENDING_OR_NOT_FOUND",
            Self::OrderNotConfirmedOrNotFound => "ORDER_NOT_CONFIRMED_OR_NOT_FOUND",
            Self::OrderNotCancellableOrNotFound => "ORDER_NOT_CANCELLABLE_OR_NOT_FOUND",
            Self::InsufficientStock => "INSUFFICIENT_STOCK",
            Self::InsufficientReserved => "INSUFFICIENT_RESERVED",
            Self::EmptyOrder => "EMPTY_ORDER",
            Self::ZeroQuantity => "ZERO_QUANTITY",
            Self::DuplicateItems => "DUPLICATE_ITEMS",
            Self::MoneyOverflow => "MONEY_OVERFLOW",
            Self::AlreadyExists => "ALREADY_EXISTS",
            Self::Conflict => "CONFLICT",
            Self::InvalidRequest => "INVALID_REQUEST",
            Self::InternalServerError => "INTERNAL_SERVER_ERROR",
            Self::ServiceUnavailable => "SERVICE_UNAVAILABLE",
            Self::CommitOutcomeUnknown => "COMMIT_OUTCOME_UNKNOWN",
            Self::InvalidJsonData => "INVALID_JSON_DATA",
            Self::UnsupportedMediaType => "UNSUPPORTED_MEDIA_TYPE",
            Self::PayloadTooLarge => "PAYLOAD_TOO_LARGE",
            Self::IdempotencyKeyReused => "IDEMPOTENCY_KEY_REUSED",
            Self::InvalidProductName => "INVALID_PRODUCT_NAME",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::ProductNotFound => "Product not found",
            Self::ProductInactive => "Product is inactive",
            Self::StockNotFound => "Stock not found",
            Self::OrderNotPendingOrNotFound => "Order is not pending or not found",
            Self::OrderNotConfirmedOrNotFound => "Order is not confirmed or not found",
            Self::OrderNotCancellableOrNotFound => "Order cannot be cancelled or not found",
            Self::InsufficientStock => "Insufficient stock",
            Self::InsufficientReserved => "Insufficient reserved stock",
            Self::EmptyOrder => "Order must contain at least one item",
            Self::ZeroQuantity => "Item quantity must be greater than zero",
            Self::DuplicateItems => "Order contains duplicate items",
            Self::MoneyOverflow => "Money calculation overflow",
            Self::AlreadyExists => "Resource already exists",
            Self::Conflict => "Conflict with current resource state",
            Self::InvalidRequest => "Invalid request",
            Self::InternalServerError => "Internal server error",
            Self::ServiceUnavailable => "Service unavailable",
            Self::CommitOutcomeUnknown => {
                "The operation outcome is unknown. Check its status before retrying."
            }
            Self::InvalidJsonData => "JSON does not match the expected request format",
            Self::UnsupportedMediaType => "Expected a JSON content type",
            Self::PayloadTooLarge => "Request body is too large",
            Self::IdempotencyKeyReused => "Idempotency key already used for a different order",
            Self::InvalidProductName => "Product name contains a null character",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();

        let response = ErrorResponse {
            code: self.code(),
            message: self.message(),
        };

        (status, Json(response)).into_response()
    }
}
