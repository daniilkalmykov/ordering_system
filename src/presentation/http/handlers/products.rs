use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
};
use uuid::Uuid;

use super::super::{CreateProductRequest, CreateProductResponse, ProductResponse};
use crate::{
    ApiError, AppState, CreateProductUseCase, GetProductUseCase, ListProductsUseCase, ProductId,
    ReadDatabase,
};

pub async fn create_product(
    State(state): State<AppState>,
    payload: Result<Json<CreateProductRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<CreateProductResponse>), ApiError> {
    let Json(request) = payload?;
    let mut database = state.database();

    let id = CreateProductUseCase::new(&mut database)
        .execute(request.into())
        .await?;

    Ok((StatusCode::CREATED, Json(id.into())))
}

pub async fn get_all_products(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Vec<ProductResponse>>), ApiError> {
    let database = state.database();

    let products: Vec<ProductResponse> = ListProductsUseCase::new(database.product_reader())
        .execute()
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok((StatusCode::OK, Json(products)))
}

pub async fn get_product(
    State(state): State<AppState>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<(StatusCode, Json<ProductResponse>), ApiError> {
    let Path(id) = path?;
    let database = state.database();

    let product = GetProductUseCase::new(database.product_reader())
        .execute(ProductId::from_uuid(id))
        .await?
        .ok_or(ApiError::ProductNotFound)?;

    Ok((StatusCode::OK, Json(product.into())))
}
