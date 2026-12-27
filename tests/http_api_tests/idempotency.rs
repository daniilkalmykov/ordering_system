//! Stage 5.3. All requests go through the production Axum router.
use super::*;
use crate::common::{CommitFault, FaultController};
use sqlx::postgres::PgPoolOptions;

async fn post_with_key(app: &Router, key: &str, body: &str) -> Response {
    let request = Request::post("/orders")
        .header(CONTENT_TYPE, JSON)
        .header("Idempotency-Key", key)
        .body(Body::from(body.to_owned()))
        .unwrap();
    timeout(Duration::from_secs(10), app.clone().oneshot(request))
        .await
        .expect("POST /orders timed out")
        .unwrap()
}

async fn created_order_id(response: Response) -> Uuid {
    let status = response.status();
    let body = read_json(response).await;
    assert_eq!(status, StatusCode::CREATED, "POST /orders returned {body}");
    let id = Uuid::parse_str(body["id"].as_str().expect("missing order ID")).unwrap();
    assert_eq!(body, json!({ "id": id }));
    id
}

async fn create_with_key(app: &Router, key: &str, body: &str) -> Uuid {
    created_order_id(post_with_key(app, key, body).await).await
}

async fn assert_rows(pool: &PgPool, orders: i64, items: i64) {
    let actual = counts(pool).await;
    assert_eq!((actual.orders, actual.order_items), (orders, items));
}

// 09. Use a new router and a new connection pool to the same database.
// JSON layout and later changes to catalog prices do not change the command.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn same_key_and_payload_return_original_order_id(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    let tea = create_product(&app, "Tea", 120).await;
    let items = [(coffee, 3), (tea, 2)];
    let body = order_body(&items);
    let first = create_with_key(&app, "client-retry", &body.to_string()).await;
    assert_rows(&pool, 1, 2).await;
    drop(app);
    sqlx::query("UPDATE products SET price = 400 WHERE id = $1")
        .bind(coffee)
        .execute(&pool)
        .await
        .unwrap();

    let fresh = PgPoolOptions::new()
        .max_connections(2)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    let app = router(&fresh);
    let pretty = serde_json::to_string_pretty(&body).unwrap();
    let replay = create_with_key(&app, "client-retry", &pretty).await;
    assert_eq!(replay, first, "the same key created a second order");
    assert_rows(&pool, 1, 2).await;
    assert_order::<Pending>(&pool, first, &[(coffee, 3, 250), (tea, 2, 120)], 990).await;

    // Deduplicating by request body alone would break both of these cases.
    let other = create_with_key(&app, "another-order", &pretty).await;
    assert_ne!(other, first);
    let plain_a = create_order(&app, &items).await;
    let plain_b = create_order(&app, &items).await;
    assert_ne!(plain_a, plain_b);
    assert_rows(&pool, 4, 8).await;
    fresh.close().await;
}

// 10. Change quantities, item order, or product IDs at fixed quantities.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn same_key_with_different_payload_is_rejected(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    let tea = create_product(&app, "Tea", 120).await;
    let original = order_body(&[(coffee, 3), (tea, 2)]).to_string();
    let id = create_with_key(&app, "fixed-key", &original).await;
    for changed in [
        [(coffee, 4), (tea, 2)],
        [(tea, 2), (coffee, 3)],
        [(tea, 3), (coffee, 2)],
    ] {
        let response = post_with_key(&app, "fixed-key", &order_body(&changed).to_string()).await;
        assert_eq!(response.status(), StatusCode::CONFLICT, "{changed:?}");
        assert_eq!(read_json(response).await["code"], "IDEMPOTENCY_KEY_REUSED");
        assert_rows(&pool, 1, 2).await;
        assert_order::<Pending>(&pool, id, &[(coffee, 3, 250), (tea, 2, 120)], 990).await;
    }
    assert_eq!(create_with_key(&app, "fixed-key", &original).await, id);
    assert_rows(&pool, 1, 2).await;
}

// 11. Separate application states share only the database.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_requests_with_same_key_create_one_order(pool: PgPool) {
    let a = router(&pool);
    let b = router(&pool);
    let coffee = create_product(&a, "Coffee", 250).await;
    let body = order_body(&[(coffee, 3)]).to_string();
    let (first, second) = tokio::join!(
        post_with_key(&a, "concurrent", &body),
        post_with_key(&b, "concurrent", &body),
    );
    let a_id = created_order_id(first).await;
    let b_id = created_order_id(second).await;
    assert_eq!(a_id, b_id, "concurrent retries returned different IDs");
    assert_rows(&pool, 1, 1).await;
    assert_order::<Pending>(&pool, a_id, &[(coffee, 3, 250)], 750).await;
}

// 12. Fail after the order header and both items reached PostgreSQL.
// nextval is not rolled back. The same trigger allows the explicit retry.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn failed_order_creation_does_not_consume_key(pool: PgPool) {
    let app = router(&pool);
    let coffee = create_product(&app, "Coffee", 250).await;
    let tea = create_product(&app, "Tea", 120).await;
    sqlx::raw_sql(
        "CREATE SEQUENCE item_fault;
         CREATE FUNCTION fail_second_item() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF NEW.position = 1 AND nextval('item_fault') = 1 THEN
                 RAISE EXCEPTION 'test fault after item insert';
             END IF;
             RETURN NULL;
         END;
         $$;
         CREATE TRIGGER item_fault AFTER INSERT ON order_items
             FOR EACH ROW EXECUTE FUNCTION fail_second_item();",
    )
    .execute(&pool)
    .await
    .unwrap();

    let failed = order_body(&[(coffee, 3), (tea, 2)]).to_string();
    let response = post_with_key(&app, "rollback", &failed).await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(read_json(response).await["code"], "SERVICE_UNAVAILABLE");
    let fired: bool = sqlx::query_scalar("SELECT is_called FROM item_fault")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        fired,
        "failure must occur after the second item was inserted"
    );
    assert_rows(&pool, 0, 0).await;

    // A changed quantity detects a key left bound to the failed payload.
    let retry = order_body(&[(coffee, 1), (tea, 2)]).to_string();
    let id = create_with_key(&app, "rollback", &retry).await;
    assert_order::<Pending>(&pool, id, &[(coffee, 1, 250), (tea, 2, 120)], 490).await;
    assert_rows(&pool, 1, 2).await;
    assert_eq!(create_with_key(&app, "rollback", &retry).await, id);
    assert_rows(&pool, 1, 2).await;
}

// 13. AppState owns a PgPool, so inject at the SQL COMMIT boundary and
// at the HTTP response boundary. The client never gets a usable first ID.
async fn interrupted_creation(
    app: &Router,
    pool: &PgPool,
    key: &str,
    product: Uuid,
    body: &str,
    controller: &FaultController,
) -> Option<Uuid> {
    match controller.on_commit().unwrap() {
        CommitFault::OutcomeUnknownBeforeApply => {
            // A deferred trigger runs on outer COMMIT, after the repository
            // has released its savepoint. P0001 maps to CommitOutcomeUnknown.
            sqlx::raw_sql(
                "CREATE SEQUENCE commit_fault;
                 CREATE FUNCTION interrupt_commit() RETURNS trigger LANGUAGE plpgsql AS $$
                 BEGIN
                     IF nextval('commit_fault') = 1 THEN
                         RAISE EXCEPTION 'test fault at commit' USING ERRCODE = 'P0001';
                     END IF;
                     RETURN NULL;
                 END;
                 $$;
                 CREATE CONSTRAINT TRIGGER commit_fault AFTER INSERT ON orders
                     DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION interrupt_commit();"
            ).execute(pool).await.unwrap();
            let response = post_with_key(app, key, body).await;
            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(read_json(response).await["code"], "COMMIT_OUTCOME_UNKNOWN");
            let fired: bool = sqlx::query_scalar("SELECT is_called FROM commit_fault")
                .fetch_one(pool)
                .await
                .unwrap();
            assert!(fired, "the deferred COMMIT trigger did not run");
            None
        }
        CommitFault::OutcomeUnknownAfterApply => {
            // Discard the successful response without reading its body.
            let response = post_with_key(app, key, body).await;
            assert_eq!(response.status(), StatusCode::CREATED);
            drop(response);
            // The test observer alone reads the committed ID before the replay.
            let ids: Vec<Uuid> =
                sqlx::query_scalar("SELECT order_id FROM order_items WHERE product_id = $1")
                    .bind(product)
                    .fetch_all(pool)
                    .await
                    .unwrap();
            assert_eq!(ids.len(), 1);
            Some(ids[0])
        }
        other => panic!("unexpected fault: {other:?}"),
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn same_key_resolves_unknown_commit_outcome(pool: PgPool) {
    let app = router(&pool);
    let controller = FaultController::new();
    for (fault, key) in [
        (CommitFault::OutcomeUnknownBeforeApply, "before-apply"),
        (CommitFault::OutcomeUnknownAfterApply, "after-apply"),
    ] {
        // One product per scenario makes duplicate detection independent of IDs.
        let product = create_product(&app, key, 250).await;
        let before = counts(&pool).await;
        controller.reset();
        controller.fail_commit_on(1, fault);
        let body = order_body(&[(product, 3)]).to_string();
        let saved = interrupted_creation(&app, &pool, key, product, &body, &controller).await;
        let applied = i64::from(matches!(fault, CommitFault::OutcomeUnknownAfterApply));
        assert_rows(&pool, before.orders + applied, before.order_items + applied).await;

        let retry = create_with_key(&router(&pool), key, &body).await;
        if let Some(first_id) = saved {
            assert_eq!(
                retry, first_id,
                "a committed order must be recovered by key"
            );
        }
        assert_order::<Pending>(&pool, retry, &[(product, 3, 250)], 750).await;
        assert_rows(&pool, before.orders + 1, before.order_items + 1).await;
    }
}
