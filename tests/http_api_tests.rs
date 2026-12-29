use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header::CONTENT_TYPE},
    response::Response,
};
use ordering_system::{
    AppState, Cancelled, Completed, Confirmed, Money, OrderId, OrderReader, Pending,
    PostgresDatabase, ReadDatabase, Status, build_router,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::time::{Duration, timeout};
use tower::ServiceExt;
use uuid::Uuid;

const JSON: &str = "application/json";
const BODY_LIMIT: usize = 2 * 1024 * 1024;

fn router(pool: &PgPool) -> Router {
    build_router(AppState::new(pool.clone()))
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    content_type: Option<&str>,
    body: impl Into<Body>,
    expected: StatusCode,
) -> Response {
    let mut request = Request::builder().method(method.clone()).uri(uri);
    if let Some(value) = content_type {
        request = request.header(CONTENT_TYPE, value);
    }
    let request = request.body(body.into()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), expected, "{method} {uri}");
    response
}

async fn get(app: &Router, uri: &str, expected: StatusCode) -> Response {
    send(app, Method::GET, uri, None, Body::empty(), expected).await
}

async fn post_json(app: &Router, uri: &str, body: Value, expected: StatusCode) -> Response {
    send(
        app,
        Method::POST,
        uri,
        Some(JSON),
        body.to_string(),
        expected,
    )
    .await
}

async fn read_json(response: Response) -> Value {
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .expect("missing Content-Type")
        .to_str()
        .unwrap();
    assert_eq!(content_type.split(';').next().unwrap().trim(), JSON);
    let bytes = to_bytes(response.into_body(), BODY_LIMIT).await.unwrap();
    serde_json::from_slice(&bytes).expect("invalid JSON in response")
}

async fn get_json(app: &Router, uri: &str) -> Value {
    read_json(get(app, uri, StatusCode::OK).await).await
}

async fn assert_empty(response: Response) {
    let bytes = to_bytes(response.into_body(), BODY_LIMIT).await.unwrap();
    assert!(
        bytes.is_empty(),
        "expected an empty body, got {} bytes",
        bytes.len()
    );
}

async fn assert_error(response: Response, code: &str, message: &str) {
    assert_eq!(
        read_json(response).await,
        json!({ "code": code, "message": message })
    );
}

async fn created_id(app: &Router, uri: &str, body: Value) -> Uuid {
    let response = post_json(app, uri, body, StatusCode::CREATED).await;
    let data = read_json(response).await;
    let id = data["id"].as_str().expect("expected a string id");
    Uuid::parse_str(id).expect("expected a UUID")
}

async fn create_product(app: &Router, name: &str, price: u64) -> Uuid {
    created_id(app, "/products", json!({ "name": name, "price": price })).await
}

async fn create_stock(app: &Router, id: Uuid, quantity: u32) {
    let body = json!({ "product_id": id, "initial_quantity": quantity });
    assert_empty(post_json(app, "/stocks", body, StatusCode::CREATED).await).await;
}

async fn stocked_product(app: &Router, name: &str, price: u64, quantity: u32) -> Uuid {
    let id = create_product(app, name, price).await;
    create_stock(app, id, quantity).await;
    id
}

async fn assert_stock(app: &Router, id: Uuid, available: u32, reserved: u32) {
    assert_eq!(
        get_json(app, &format!("/stocks/{id}")).await,
        json!({ "product_id": id, "available": available, "reserved": reserved }),
        "stock for product {id}"
    );
}

async fn assert_missing_stock(app: &Router, id: Uuid) {
    let response = get(app, &format!("/stocks/{id}"), StatusCode::NOT_FOUND).await;
    assert_error(response, "STOCK_NOT_FOUND", "Stock not found").await;
}

fn order_body(items: &[(Uuid, u32)]) -> Value {
    let items: Vec<_> = items
        .iter()
        .map(|&(id, quantity)| json!({ "product_id": id, "quantity": quantity }))
        .collect();
    json!({ "items": items })
}

async fn create_order(app: &Router, items: &[(Uuid, u32)]) -> Uuid {
    created_id(app, "/orders", order_body(items)).await
}

async fn order_action(app: &Router, id: Uuid, action: &str, expected: StatusCode) -> Response {
    let uri = format!("/orders/{id}/{action}");
    send(app, Method::POST, &uri, None, Body::empty(), expected).await
}

async fn act(app: &Router, id: Uuid, action: &str) {
    assert_empty(order_action(app, id, action, StatusCode::NO_CONTENT).await).await;
}

async fn assert_order<S: Status>(pool: &PgPool, id: Uuid, items: &[(Uuid, u32, u64)], total: u64) {
    let db = PostgresDatabase::from_pool(pool.clone());
    let order = db
        .order_reader()
        .find_by_id::<S>(OrderId::from_uuid(id))
        .await
        .unwrap()
        .unwrap_or_else(|| {
            panic!(
                "expected order {id} in state {}",
                std::any::type_name::<S>()
            )
        });
    assert_eq!(*order.id().as_uuid(), id);
    let actual: Vec<_> = order
        .items()
        .iter()
        .map(|item| {
            (
                *item.id().as_uuid(),
                item.quantity(),
                item.unit_price().as_minor_units(),
            )
        })
        .collect();
    assert_eq!(actual, items, "items for order {id}");
    assert_eq!(
        order.total_price(),
        Money::new(total),
        "total for order {id}"
    );
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
struct RowCounts {
    products: i64,
    stocks: i64,
    orders: i64,
    order_items: i64,
}

async fn counts(pool: &PgPool) -> RowCounts {
    sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM products) AS products,
                (SELECT COUNT(*) FROM stocks) AS stocks,
                (SELECT COUNT(*) FROM orders) AS orders,
                (SELECT COUNT(*) FROM order_items) AS order_items",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn assert_rejected_post(
    app: &Router,
    pool: &PgPool,
    uri: &str,
    body: Value,
    status: StatusCode,
    code: &str,
    message: &str,
) {
    let before = counts(pool).await;
    let response = post_json(app, uri, body, status).await;
    assert_error(response, code, message).await;
    assert_eq!(counts(pool).await, before, "POST {uri} changed row counts");
}

async fn assert_invalid_data(app: &Router, pool: &PgPool, uri: &str, body: Value) {
    assert_rejected_post(
        app,
        pool,
        uri,
        body,
        StatusCode::UNPROCESSABLE_ENTITY,
        "INVALID_JSON_DATA",
        "JSON does not match the expected request format",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn health_works_with_closed_pool(pool: PgPool) {
    let app = router(&pool);
    pool.close().await;
    assert_empty(get(&app, "/health", StatusCode::OK).await).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn ready_returns_ok(pool: PgPool) {
    let app = router(&pool);
    assert_empty(get(&app, "/ready", StatusCode::OK).await).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn ready_returns_unavailable_with_closed_pool(pool: PgPool) {
    let app = router(&pool);
    pool.close().await;
    assert_empty(get(&app, "/ready", StatusCode::SERVICE_UNAVAILABLE).await).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_and_get_product(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", 250).await;
    assert_eq!(
        get_json(&app, &format!("/products/{id}")).await,
        json!({ "id": id, "name": "Coffee", "price": 250, "is_active": true })
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn http_rejects_product_name_with_null_character(pool: PgPool) {
    let app = router(&pool);
    create_product(&app, "Tea", 120).await;

    assert_rejected_post(
        &app,
        &pool,
        "/products",
        json!({ "name": "Cof\0fee", "price": 250 }),
        StatusCode::UNPROCESSABLE_ENTITY,
        "INVALID_PRODUCT_NAME",
        "Product name contains a null character",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn list_products_returns_empty_array(pool: PgPool) {
    let app = router(&pool);
    assert_eq!(get_json(&app, "/products").await, json!([]));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn list_products_returns_all_products(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    let tea = create_product(&app, "Tea", 120).await;
    assert_ne!(coffee, tea);

    let data = get_json(&app, "/products").await;
    let products = data.as_array().expect("expected an array");
    assert_eq!(products.len(), 2);
    for expected in [
        json!({ "id": coffee, "name": "Coffee", "price": 250, "is_active": true }),
        json!({ "id": tea, "name": "Tea", "price": 120, "is_active": true }),
    ] {
        assert!(products.contains(&expected), "missing {expected} in {data}");
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn get_unknown_product_returns_not_found(pool: PgPool) {
    let app = router(&pool);
    let uri = format!("/products/{}", Uuid::new_v4());
    let response = get(&app, &uri, StatusCode::NOT_FOUND).await;
    assert_error(response, "PRODUCT_NOT_FOUND", "Product not found").await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_and_get_stock(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", 250).await;
    create_stock(&app, id, 10).await;
    assert_stock(&app, id, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn get_missing_stock_returns_not_found(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", 250).await;
    assert_missing_stock(&app, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_stock_requires_existing_product(pool: PgPool) {
    let app = router(&pool);
    let id = Uuid::new_v4();
    assert_rejected_post(
        &app,
        &pool,
        "/stocks",
        json!({ "product_id": id, "initial_quantity": 10 }),
        StatusCode::NOT_FOUND,
        "PRODUCT_NOT_FOUND",
        "Product not found",
    )
    .await;
    assert_missing_stock(&app, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn duplicate_stock_preserves_quantity(pool: PgPool) {
    let app = router(&pool);
    let id = stocked_product(&app, "Coffee", 250, 10).await;
    assert_rejected_post(
        &app,
        &pool,
        "/stocks",
        json!({ "product_id": id, "initial_quantity": 25 }),
        StatusCode::CONFLICT,
        "ALREADY_EXISTS",
        "Resource already exists",
    )
    .await;
    assert_stock(&app, id, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_persists_pending_order(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let tea = stocked_product(&app, "Tea", 120, 8).await;
    let id = create_order(&app, &[(coffee, 3), (tea, 2)]).await;

    assert_order::<Pending>(&pool, id, &[(coffee, 3, 250), (tea, 2, 120)], 990).await;
    assert_stock(&app, coffee, 10, 0).await;
    assert_stock(&app, tea, 8, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_rejects_empty_items(pool: PgPool) {
    let app = router(&pool);
    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[]),
        StatusCode::UNPROCESSABLE_ENTITY,
        "EMPTY_ORDER",
        "Order must contain at least one item",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_rejects_zero_quantity(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[(coffee, 0)]),
        StatusCode::UNPROCESSABLE_ENTITY,
        "ZERO_QUANTITY",
        "Item quantity must be greater than zero",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_rejects_duplicate_items(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[(coffee, 1), (coffee, 2)]),
        StatusCode::UNPROCESSABLE_ENTITY,
        "DUPLICATE_ITEMS",
        "Order contains duplicate items",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn create_order_rejects_missing_product(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[(coffee, 3), (Uuid::new_v4(), 2)]),
        StatusCode::NOT_FOUND,
        "PRODUCT_NOT_FOUND",
        "Product not found",
    )
    .await;
    assert_stock(&app, coffee, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_reserves_all_items(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let tea = stocked_product(&app, "Tea", 120, 8).await;
    let id = create_order(&app, &[(coffee, 3), (tea, 2)]).await;

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &[(coffee, 3, 250), (tea, 2, 120)], 990).await;
    let db = PostgresDatabase::from_pool(pool.clone());
    let pending = db
        .order_reader()
        .find_by_id::<Pending>(OrderId::from_uuid(id))
        .await
        .unwrap();
    assert!(pending.is_none(), "order {id} is still pending");
    assert_stock(&app, coffee, 7, 3).await;
    assert_stock(&app, tea, 6, 2).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_pending_preserves_other_reservations(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let first = create_order(&app, &[(coffee, 3)]).await;
    act(&app, first, "confirm").await;
    let second = create_order(&app, &[(coffee, 2)]).await;
    assert_order::<Pending>(&pool, second, &[(coffee, 2, 250)], 500).await;
    assert_stock(&app, coffee, 7, 3).await;

    act(&app, second, "cancel").await;
    assert_order::<Cancelled>(&pool, second, &[(coffee, 2, 250)], 500).await;
    assert_order::<Confirmed>(&pool, first, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 7, 3).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_confirmed_releases_stock(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 7, 3).await;

    act(&app, id, "cancel").await;
    assert_order::<Cancelled>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn full_order_lifecycle(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    let items = [(coffee, 3, 250)];
    assert_order::<Pending>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 10, 0).await;

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;

    act(&app, id, "complete").await;
    assert_order::<Completed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_rolls_back_on_insufficient_stock(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    let tea = create_product(&app, "Tea", 120).await;

    // Confirmation processes stocks in ascending product ID order.
    let first = coffee.min(tea);
    let second = coffee.max(tea);
    create_stock(&app, first, 10).await;
    create_stock(&app, second, 2).await;

    let id = create_order(&app, &[(coffee, 5), (tea, 5)]).await;
    let items = [(coffee, 5, 250), (tea, 5, 120)];
    assert_order::<Pending>(&pool, id, &items, 1850).await;

    let response = order_action(&app, id, "confirm", StatusCode::CONFLICT).await;
    assert_error(response, "INSUFFICIENT_STOCK", "Insufficient stock").await;
    assert_order::<Pending>(&pool, id, &items, 1850).await;
    assert_stock(&app, first, 10, 0).await;
    assert_stock(&app, second, 2, 0).await;
}

async fn confirm_without_second_stock(app: &Router, pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    let coffee = create_product(app, "Coffee", 250).await;
    let tea = create_product(app, "Tea", 120).await;
    let stocked = coffee.min(tea);
    let missing = coffee.max(tea);
    create_stock(app, stocked, 10).await;

    let id = create_order(app, &[(coffee, 3), (tea, 2)]).await;
    let items = [(coffee, 3, 250), (tea, 2, 120)];
    assert_order::<Pending>(pool, id, &items, 990).await;

    let response = order_action(app, id, "confirm", StatusCode::NOT_FOUND).await;
    assert_error(response, "STOCK_NOT_FOUND", "Stock not found").await;
    assert_order::<Pending>(pool, id, &items, 990).await;
    assert_stock(app, stocked, 10, 0).await;
    assert_missing_stock(app, missing).await;
    (id, coffee, tea)
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_rolls_back_on_missing_stock(pool: PgPool) {
    let app = router(&pool);
    confirm_without_second_stock(&app, &pool).await;
}

async fn assert_action_conflict(app: &Router, id: Uuid, action: &str) {
    let (code, message) = match action {
        "confirm" => (
            "ORDER_NOT_PENDING_OR_NOT_FOUND",
            "Order is not pending or not found",
        ),
        "complete" => (
            "ORDER_NOT_CONFIRMED_OR_NOT_FOUND",
            "Order is not confirmed or not found",
        ),
        "cancel" => (
            "ORDER_NOT_CANCELLABLE_OR_NOT_FOUND",
            "Order cannot be cancelled or not found",
        ),
        _ => panic!("unexpected order action {action}"),
    };
    let response = order_action(app, id, action, StatusCode::CONFLICT).await;
    assert_error(response, code, message).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn invalid_transitions_preserve_order_and_stock(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    let items = [(coffee, 3, 250)];

    assert_order::<Pending>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 10, 0).await;
    assert_action_conflict(&app, id, "complete").await;
    assert_order::<Pending>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 10, 0).await;

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;
    assert_action_conflict(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;

    act(&app, id, "complete").await;
    assert_order::<Completed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 0).await;
    assert_action_conflict(&app, id, "cancel").await;
    assert_order::<Completed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn unknown_order_actions_return_conflict(pool: PgPool) {
    let app = router(&pool);
    let id = Uuid::new_v4();
    let before = counts(&pool).await;
    assert_eq!((before.orders, before.order_items), (0, 0));
    for action in ["confirm", "complete", "cancel"] {
        assert_action_conflict(&app, id, action).await;
        assert_eq!(counts(&pool).await, before, "unexpected write on {action}");
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn stock_routes_cannot_change_orders(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    let items = [(coffee, 3, 250)];

    assert_order::<Pending>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 10, 0).await;
    let uri = format!("/stocks/{id}/confirm");
    send(
        &app,
        Method::POST,
        &uri,
        None,
        Body::empty(),
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_order::<Pending>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 10, 0).await;

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;
    let uri = format!("/stocks/{id}/complete");
    send(
        &app,
        Method::POST,
        &uri,
        None,
        Body::empty(),
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn invalid_path_uuid_returns_json_error(pool: PgPool) {
    let app = router(&pool);
    let before = counts(&pool).await;
    for (method, uri) in [
        (Method::GET, "/products/bad-id"),
        (Method::GET, "/stocks/bad-id"),
        (Method::POST, "/orders/bad-id/confirm"),
        (Method::POST, "/orders/bad-id/cancel"),
        (Method::POST, "/orders/bad-id/complete"),
    ] {
        let response = send(
            &app,
            method,
            uri,
            None,
            Body::empty(),
            StatusCode::BAD_REQUEST,
        )
        .await;
        assert_error(response, "INVALID_REQUEST", "Invalid request").await;
        assert_eq!(counts(&pool).await, before, "{uri}");
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn malformed_json_returns_bad_request(pool: PgPool) {
    let app = router(&pool);
    let before = counts(&pool).await;
    let response = send(
        &app,
        Method::POST,
        "/orders",
        Some(JSON),
        r#"{"items":"#,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_error(response, "INVALID_REQUEST", "Invalid request").await;
    assert_eq!(counts(&pool).await, before);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn invalid_json_fields_return_unprocessable_entity(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", 250).await;
    for (uri, body) in [
        ("/products", json!({ "price": 250 })),
        (
            "/stocks",
            json!({ "product_id": id, "initial_quantity": -1 }),
        ),
        (
            "/orders",
            json!({ "items": [{ "product_id": "bad-id", "quantity": 3 }] }),
        ),
    ] {
        assert_invalid_data(&app, &pool, uri, body).await;
    }
    assert_missing_stock(&app, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn wrong_content_type_returns_unsupported_media_type(pool: PgPool) {
    let app = router(&pool);
    let before = counts(&pool).await;
    let body = json!({ "name": "Coffee", "price": 250 });
    for content_type in [Some("text/plain"), None] {
        let response = send(
            &app,
            Method::POST,
            "/products",
            content_type,
            body.to_string(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        )
        .await;
        assert_error(
            response,
            "UNSUPPORTED_MEDIA_TYPE",
            "Expected a JSON content type",
        )
        .await;
        assert_eq!(counts(&pool).await, before);
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn oversized_body_returns_payload_too_large(pool: PgPool) {
    let app = router(&pool);
    assert_rejected_post(
        &app,
        &pool,
        "/products",
        json!({ "name": "a".repeat(BODY_LIMIT + 1), "price": 250 }),
        StatusCode::PAYLOAD_TOO_LARGE,
        "PAYLOAD_TOO_LARGE",
        "Request body is too large",
    )
    .await;
    assert_eq!(get_json(&app, "/products").await, json!([]));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn inactive_product_rejects_order(pool: PgPool) {
    let app = router(&pool);
    let id = stocked_product(&app, "Coffee", 250, 10).await;
    let updated = sqlx::query("UPDATE products SET is_active = FALSE WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(updated.rows_affected(), 1);

    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[(id, 3)]),
        StatusCode::CONFLICT,
        "PRODUCT_INACTIVE",
        "Product is inactive",
    )
    .await;
    assert_stock(&app, id, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn order_total_overflow_is_rejected(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", u64::MAX).await;
    assert_rejected_post(
        &app,
        &pool,
        "/orders",
        order_body(&[(id, 2)]),
        StatusCode::UNPROCESSABLE_ENTITY,
        "MONEY_OVERFLOW",
        "Money calculation overflow",
    )
    .await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn product_price_round_trips_u64_max(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", u64::MAX).await;
    let product = get_json(&app, &format!("/products/{id}")).await;
    assert_eq!(product["id"], json!(id));
    assert_eq!(product["price"].as_u64(), Some(u64::MAX));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn stock_quantity_boundaries(pool: PgPool) {
    let app = router(&pool);
    for (name, quantity) in [("Coffee", 0), ("Tea", u32::MAX)] {
        let id = stocked_product(&app, name, 250, quantity).await;
        assert_stock(&app, id, quantity, 0).await;
    }

    let id = create_product(&app, "Milk", 100).await;
    let too_many = u64::from(u32::MAX) + 1;
    assert_invalid_data(
        &app,
        &pool,
        "/stocks",
        json!({ "product_id": id, "initial_quantity": too_many }),
    )
    .await;
    assert_missing_stock(&app, id).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn wrong_method_is_rejected(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    get(
        &app,
        &format!("/orders/{id}/confirm"),
        StatusCode::METHOD_NOT_ALLOWED,
    )
    .await;
    assert_order::<Pending>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn database_failure_returns_service_unavailable(pool: PgPool) {
    let app = router(&pool);
    pool.close().await;
    let response = get(&app, "/products", StatusCode::SERVICE_UNAVAILABLE).await;
    assert_error(response, "SERVICE_UNAVAILABLE", "Service unavailable").await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn confirm_succeeds_after_missing_stock_is_created(pool: PgPool) {
    let app = router(&pool);
    let (id, coffee, tea) = confirm_without_second_stock(&app, &pool).await;
    let missing = coffee.max(tea);
    create_stock(&app, missing, 10).await;

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &[(coffee, 3, 250), (tea, 2, 120)], 990).await;
    assert_stock(&app, coffee, 7, 3).await;
    assert_stock(&app, tea, 8, 2).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn cancel_releases_only_its_own_reservation(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let first = create_order(&app, &[(coffee, 3)]).await;
    let second = create_order(&app, &[(coffee, 2)]).await;
    act(&app, first, "confirm").await;
    act(&app, second, "confirm").await;
    assert_stock(&app, coffee, 5, 5).await;

    act(&app, first, "cancel").await;
    assert_order::<Cancelled>(&pool, first, &[(coffee, 3, 250)], 750).await;
    assert_order::<Confirmed>(&pool, second, &[(coffee, 2, 250)], 500).await;
    assert_stock(&app, coffee, 8, 2).await;

    act(&app, second, "complete").await;
    assert_order::<Completed>(&pool, second, &[(coffee, 2, 250)], 500).await;
    assert_order::<Cancelled>(&pool, first, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 8, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn order_keeps_original_unit_price(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    assert_order::<Pending>(&pool, id, &[(coffee, 3, 250)], 750).await;

    let updated = sqlx::query("UPDATE products SET price = 400 WHERE id = $1")
        .bind(coffee)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(updated.rows_affected(), 1);
    let uri = format!("/products/{coffee}");
    assert_eq!(get_json(&app, &uri).await["price"], 400);

    act(&app, id, "confirm").await;
    assert_order::<Confirmed>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 7, 3).await;
    assert_eq!(get_json(&app, &uri).await["price"], 400);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn unknown_fields_are_rejected(pool: PgPool) {
    let app = router(&pool);
    let id = create_product(&app, "Coffee", 250).await;
    assert_invalid_data(
        &app,
        &pool,
        "/products",
        json!({ "name": "Tea", "price": 120, "is_active": false }),
    )
    .await;
    assert_invalid_data(
        &app,
        &pool,
        "/stocks",
        json!({ "product_id": id, "initial_quantity": 10, "reserved": 2 }),
    )
    .await;
    assert_missing_stock(&app, id).await;

    create_stock(&app, id, 10).await;
    assert_invalid_data(
        &app,
        &pool,
        "/orders",
        json!({ "items": [{ "product_id": id, "quantity": 3, "unit_price": 1 }] }),
    )
    .await;
    assert_stock(&app, id, 10, 0).await;
}

async fn concurrent_order_action(app: &Router, id: Uuid, action: &str) -> Response {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/orders/{id}/{action}"))
        .body(Body::empty())
        .unwrap();

    app.clone().oneshot(request).await.unwrap()
}

async fn run_concurrently(
    app: &Router,
    (first_id, first_action): (Uuid, &str),
    (second_id, second_action): (Uuid, &str),
) -> (Response, Response) {
    timeout(Duration::from_secs(10), async {
        tokio::join!(
            concurrent_order_action(app, first_id, first_action),
            concurrent_order_action(app, second_id, second_action),
        )
    })
    .await
    .unwrap_or_else(|_| {
        panic!("timed out waiting for {first_action} {first_id} and {second_action} {second_id}")
    })
}

enum Winner {
    First,
    Second,
}

async fn assert_one_success(first: Response, second: Response) -> (Winner, Value) {
    let (winner, success, conflict) = match (first.status(), second.status()) {
        (StatusCode::NO_CONTENT, StatusCode::CONFLICT) => (Winner::First, first, second),
        (StatusCode::CONFLICT, StatusCode::NO_CONTENT) => (Winner::Second, second, first),
        statuses => panic!("expected one 204 and one 409, got {statuses:?}"),
    };
    assert_empty(success).await;
    (winner, read_json(conflict).await)
}

fn assert_conflict_code(error: &Value, alternative: &str) {
    assert!(
        error["code"] == "CONFLICT" || error["code"] == alternative,
        "expected CONFLICT or {alternative}, got {error}"
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_orders_compete_for_last_item(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 1).await;
    let a = create_order(&app, &[(coffee, 1)]).await;
    let b = create_order(&app, &[(coffee, 1)]).await;
    assert_ne!(a, b);
    assert_stock(&app, coffee, 1, 0).await;
    let items = [(coffee, 1, 250)];

    tokio::join!(
        assert_order::<Pending>(&pool, a, &items, 250),
        assert_order::<Pending>(&pool, b, &items, 250),
    );

    let (first, second) = run_concurrently(&app, (a, "confirm"), (b, "confirm")).await;
    let (winner, error) = assert_one_success(first, second).await;
    assert_conflict_code(&error, "INSUFFICIENT_STOCK");

    let (confirmed, pending) = match winner {
        Winner::First => (a, b),
        Winner::Second => (b, a),
    };
    assert_order::<Confirmed>(&pool, confirmed, &items, 250).await;
    assert_order::<Pending>(&pool, pending, &items, 250).await;
    assert_stock(&app, coffee, 0, 1).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_confirmation_of_same_order(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let id = create_order(&app, &[(coffee, 3)]).await;
    let items = [(coffee, 3, 250)];
    tokio::join!(
        assert_order::<Pending>(&pool, id, &items, 750),
        assert_stock(&app, coffee, 10, 0),
    );

    let (first, second) = run_concurrently(&app, (id, "confirm"), (id, "confirm")).await;
    let (_, error) = assert_one_success(first, second).await;
    assert_conflict_code(&error, "ORDER_NOT_PENDING_OR_NOT_FOUND");

    assert_order::<Confirmed>(&pool, id, &items, 750).await;
    assert_stock(&app, coffee, 7, 3).await;
}

async fn confirmed_coffee_order(app: &Router, pool: &PgPool) -> (Uuid, Uuid) {
    let coffee = stocked_product(app, "Coffee", 250, 10).await;
    let id = create_order(app, &[(coffee, 3)]).await;
    act(app, id, "confirm").await;
    let items = [(coffee, 3, 250)];
    tokio::join!(
        assert_order::<Confirmed>(pool, id, &items, 750),
        assert_stock(app, coffee, 7, 3),
    );
    (id, coffee)
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_cancellation_of_same_order(pool: PgPool) {
    let app = router(&pool);
    let (id, coffee) = confirmed_coffee_order(&app, &pool).await;

    let (first, second) = run_concurrently(&app, (id, "cancel"), (id, "cancel")).await;
    let (_, error) = assert_one_success(first, second).await;
    assert_conflict_code(&error, "ORDER_NOT_CANCELLABLE_OR_NOT_FOUND");

    assert_order::<Cancelled>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 10, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_completion_of_same_order(pool: PgPool) {
    let app = router(&pool);
    let (id, coffee) = confirmed_coffee_order(&app, &pool).await;

    let (first, second) = run_concurrently(&app, (id, "complete"), (id, "complete")).await;
    let (_, error) = assert_one_success(first, second).await;
    assert_conflict_code(&error, "ORDER_NOT_CONFIRMED_OR_NOT_FOUND");

    assert_order::<Completed>(&pool, id, &[(coffee, 3, 250)], 750).await;
    assert_stock(&app, coffee, 7, 0).await;
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_cancel_and_complete(pool: PgPool) {
    let app = router(&pool);
    let (id, coffee) = confirmed_coffee_order(&app, &pool).await;

    let (cancel, complete) = run_concurrently(&app, (id, "cancel"), (id, "complete")).await;
    let (winner, error) = assert_one_success(cancel, complete).await;
    match winner {
        Winner::First => {
            assert_conflict_code(&error, "ORDER_NOT_CONFIRMED_OR_NOT_FOUND");
            assert_order::<Cancelled>(&pool, id, &[(coffee, 3, 250)], 750).await;
            assert_stock(&app, coffee, 10, 0).await;
        }
        Winner::Second => {
            assert_conflict_code(&error, "ORDER_NOT_CANCELLABLE_OR_NOT_FOUND");
            assert_order::<Completed>(&pool, id, &[(coffee, 3, 250)], 750).await;
            assert_stock(&app, coffee, 7, 0).await;
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_orders_with_independent_stocks(pool: PgPool) {
    let app = router(&pool);
    let coffee = stocked_product(&app, "Coffee", 250, 10).await;
    let tea = stocked_product(&app, "Tea", 120, 20).await;
    assert_ne!(coffee, tea);
    let a = create_order(&app, &[(coffee, 3)]).await;
    let b = create_order(&app, &[(tea, 5)]).await;
    assert_ne!(a, b);
    tokio::join!(
        assert_stock(&app, coffee, 10, 0),
        assert_stock(&app, tea, 20, 0),
    );

    let (first, second) = run_concurrently(&app, (a, "confirm"), (b, "confirm")).await;
    assert_eq!(first.status(), StatusCode::NO_CONTENT, "order {a}");
    assert_eq!(second.status(), StatusCode::NO_CONTENT, "order {b}");
    assert_empty(first).await;
    assert_empty(second).await;

    assert_order::<Confirmed>(&pool, a, &[(coffee, 3, 250)], 750).await;
    assert_order::<Confirmed>(&pool, b, &[(tea, 5, 120)], 600).await;
    assert_stock(&app, coffee, 7, 3).await;
    assert_stock(&app, tea, 15, 5).await;
}

pub mod common;
#[path = "http_api_tests/idempotency.rs"]
mod idempotency;
#[path = "http_api_tests/inventory.rs"]
mod inventory;
