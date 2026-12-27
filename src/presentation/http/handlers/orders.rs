use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, StatusCode},
};
use uuid::Uuid;

use crate::{
    ApiError, AppState, CancelOrderCommand, CancelOrderUseCase, CompleteOrderCommand,
    CompleteOrderUseCase, ConfirmOrderCommand, ConfirmOrderUseCase, CreateOrderUseCase,
    IdempotencyKey, OrderId,
};

use super::super::{CreateOrderRequest, CreateOrderResponse};

pub async fn create_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<CreateOrderRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<CreateOrderResponse>), ApiError> {
    let key = extract_idempotency_key(&headers)?;

    let Json(request) = payload?;

    let mut database = state.database();
    let mut create_order_use_case = CreateOrderUseCase::new(&mut database);

    let id = match key {
        Some(key) => {
            create_order_use_case
                .execute_with_key(request.into(), &key)
                .await?
        }
        None => create_order_use_case.execute(request.into()).await?,
    };

    Ok((StatusCode::CREATED, Json(id.into())))
}

pub async fn confirm_order(
    State(state): State<AppState>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let Path(id) = path?;
    let mut database = state.database();

    ConfirmOrderUseCase::new(&mut database)
        .execute(ConfirmOrderCommand {
            order_id: OrderId::from_uuid(id),
        })
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn complete_order(
    State(state): State<AppState>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let Path(id) = path?;
    let mut database = state.database();

    CompleteOrderUseCase::new(&mut database)
        .execute(CompleteOrderCommand {
            order_id: OrderId::from_uuid(id),
        })
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn cancel_order(
    State(state): State<AppState>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let Path(id) = path?;
    let mut database = state.database();

    CancelOrderUseCase::new(&mut database)
        .execute(CancelOrderCommand {
            order_id: OrderId::from_uuid(id),
        })
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

fn extract_idempotency_key(headers: &HeaderMap) -> Result<Option<IdempotencyKey>, ApiError> {
    let mut values = headers.get_all("Idempotency-Key").iter();

    let Some(value) = values.next() else {
        return Ok(None);
    };

    if values.next().is_some() {
        return Err(ApiError::InvalidRequest);
    }

    let text = value.to_str().map_err(|_| ApiError::InvalidRequest)?;

    Ok(Some(IdempotencyKey::new(text.to_owned())?))
}
