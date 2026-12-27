//! Stage 5.3.1. Key validation and the POST /orders header contract.
//! cargo test --locked --test idempotency_key_tests -- --include-ignored
use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, Request, StatusCode, header::CONTENT_TYPE},
};
use ordering_system::{
    ApiError, AppState, CreateOrderError, IdempotencyKey, IdempotencyKeyError, build_router,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn key_is_case_sensitive_and_preserves_input() {
    let upper = IdempotencyKey::new("Order-42".to_owned()).unwrap();
    let lower = IdempotencyKey::new("order-42".to_owned()).unwrap();
    assert_eq!(upper.as_str(), "Order-42");
    assert_ne!(upper, lower);
}

#[test]
fn key_rejects_empty_and_whitespace_only_values() {
    for input in ["", " ", "   ", "\t\n"] {
        assert_eq!(
            IdempotencyKey::new(input.to_owned()),
            Err(IdempotencyKeyError::Empty)
        );
    }
}

#[test]
fn key_limit_is_inclusive_and_measured_in_bytes() {
    for valid in [
        "a".repeat(254),
        "a".repeat(255),
        format!("{}a", "я".repeat(127)),
    ] {
        assert_eq!(IdempotencyKey::new(valid.clone()).unwrap().as_str(), valid);
    }
    for invalid in ["a".repeat(256), "я".repeat(128)] {
        assert_eq!(
            IdempotencyKey::new(invalid),
            Err(IdempotencyKeyError::TooLong)
        );
    }
}

#[test]
fn key_reuse_has_a_distinct_api_error() {
    let error = ApiError::from(CreateOrderError::IdempotencyKeyReused);
    assert_eq!(error.status_code(), StatusCode::CONFLICT);
    assert_eq!(error.code(), "IDEMPOTENCY_KEY_REUSED");
    assert_eq!(
        error.message(),
        "Idempotency key already used for a different order"
    );
}

async fn product(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO products (id, name, price, is_active) VALUES ($1, 'Tea', 150, true)")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn post(pool: &PgPool, product_id: Uuid, keys: &[&[u8]]) -> (StatusCode, Value) {
    let body = json!({"items": [{"product_id": product_id, "quantity": 2}]});
    let mut request = Request::post("/orders")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    for (n, key) in keys.iter().enumerate() {
        let name = if n == 0 {
            "Idempotency-Key"
        } else {
            "idempotency-key"
        };
        request
            .headers_mut()
            .append(name, HeaderValue::from_bytes(key).unwrap());
    }
    let response = build_router(AppState::new(pool.clone()))
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn check_rows(pool: &PgPool, count: i64) {
    let rows: (i64, i64) =
        sqlx::query_as("SELECT (SELECT COUNT(*) FROM orders), (SELECT COUNT(*) FROM order_items)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(rows, (count, count));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn missing_key_allows_two_independent_orders(pool: PgPool) {
    let id = product(&pool).await;
    let (first_status, first) = post(&pool, id, &[]).await;
    let (second_status, second) = post(&pool, id, &[]).await;
    assert_eq!(first_status, StatusCode::CREATED);
    assert_eq!(second_status, StatusCode::CREATED);
    assert_ne!(first["id"], second["id"]);
    check_rows(&pool, 2).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn http_accepts_254_and_255_bytes(pool: PgPool) {
    let id = product(&pool).await;
    for len in [254, 255] {
        let key = vec![b'x'; len];
        let (status, body) = post(&pool, id, &[&key]).await;
        assert_eq!(status, StatusCode::CREATED, "{len} bytes: {body}");
        Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();
    }
    check_rows(&pool, 2).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn invalid_keys_return_400_without_inserting_rows(pool: PgPool) {
    let id = product(&pool).await;
    let invalid: [&[u8]; 4] = [b"", b"   ", &[0xff], &[b'x'; 256]];
    for key in invalid {
        let (status, body) = post(&pool, id, &[key]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{key:?}");
        assert_eq!(body["code"], "INVALID_REQUEST");
        check_rows(&pool, 0).await;
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn duplicate_headers_are_rejected_even_when_values_match(pool: PgPool) {
    let id = product(&pool).await;
    for second in [b"order-1", b"order-2"] {
        let (status, body) = post(&pool, id, &[b"order-1", second]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "INVALID_REQUEST");
        check_rows(&pool, 0).await;
    }
}
