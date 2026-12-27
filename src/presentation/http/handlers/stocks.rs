use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
};
use uuid::Uuid;

use super::super::{CreateStockRequest, StockResponse};
use crate::{ApiError, AppState, CreateStockUseCase, GetStockUseCase, ProductId, ReadDatabase};

pub async fn create_stock(
    State(state): State<AppState>,
    payload: Result<Json<CreateStockRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(request) = payload?;

    let mut database = state.database();

    CreateStockUseCase::new(&mut database)
        .execute(request.into())
        .await?;

    Ok(StatusCode::CREATED)
}

pub async fn get_stock(
    State(state): State<AppState>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<(StatusCode, Json<StockResponse>), ApiError> {
    let Path(id) = path?;
    let database = state.database();

    let stock = GetStockUseCase::new(database.stock_reader())
        .execute(ProductId::from_uuid(id))
        .await?
        .ok_or(ApiError::StockNotFound)?;

    Ok((StatusCode::OK, Json(stock.into())))
}
