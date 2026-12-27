//! Stage 5.4. Barrier before HTTP dispatch, never while holding a pool slot.
use super::*;
use std::{collections::HashMap, sync::Arc};
use tokio::{sync::Barrier, task::JoinSet};

async fn run_batch(app: &Router, commands: &[(Uuid, &'static str)]) -> HashMap<Uuid, Response> {
    let start = Arc::new(Barrier::new(commands.len()));
    let mut tasks = JoinSet::new();
    for &(id, action) in commands {
        let start = start.clone();
        let app = app.clone();
        tasks.spawn(async move {
            start.wait().await;
            (id, concurrent_order_action(&app, id, action).await)
        });
    }

    timeout(Duration::from_secs(15), async {
        let mut results = HashMap::new();
        while let Some(task) = tasks.join_next().await {
            let (id, response) = task.unwrap();
            assert!(
                results.insert(id, response).is_none(),
                "duplicate order {id}"
            );
        }
        assert_eq!(results.len(), commands.len());
        results
    })
    .await
    .expect("concurrent HTTP requests stalled")
}

// Also aggregate the actual item quantities in PostgreSQL. An HTTP response
// alone does not prove that a reservation or status change was persisted.
async fn assert_inventory(
    app: &Router,
    pool: &PgPool,
    product: Uuid,
    initial: u32,
    confirmed: u32,
    completed: u32,
) {
    let (available, reserved, held, consumed): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT s.available, s.reserved,
                COALESCE(SUM(i.quantity) FILTER (WHERE o.status = 'Confirmed'), 0)::bigint,
                COALESCE(SUM(i.quantity) FILTER (WHERE o.status = 'Completed'), 0)::bigint
         FROM stocks s
         LEFT JOIN order_items i ON i.product_id = s.product_id
         LEFT JOIN orders o ON o.id = i.order_id
         WHERE s.product_id = $1
         GROUP BY s.product_id, s.available, s.reserved",
    )
    .bind(product)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(held, i64::from(confirmed));
    assert_eq!(consumed, i64::from(completed));
    assert_eq!(
        reserved, held,
        "reserved stock differs from confirmed items"
    );
    assert_eq!(available + reserved + consumed, i64::from(initial));
    assert_stock(app, product, initial - confirmed - completed, confirmed).await;
}

// 14. There may be fewer than ten winners in the first wave. Once contention
// stops, retries for the remaining Pending orders must fill all ten slots.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn many_orders_cannot_oversell_stock(pool: PgPool) {
    const INITIAL: u32 = 10;
    let app = router(&pool);
    let product = stocked_product(&app, "Coffee", 250, INITIAL).await;
    let mut commands = Vec::new();
    let items = [(product, 1, 250)];
    for _ in 0..20 {
        let id = create_order(&app, &[(product, 1)]).await;
        commands.push((id, "confirm"));
    }
    assert_eq!(counts(&pool).await.orders, 20);
    let results = run_batch(&app, &commands).await;
    let mut pending = Vec::new();
    let mut confirmed = 0;
    let mut saw_shortage = false;
    for (id, response) in results {
        match response.status() {
            StatusCode::NO_CONTENT => {
                assert_empty(response).await;
                assert_order::<Confirmed>(&pool, id, &items, 250).await;
                confirmed += 1;
            }
            StatusCode::CONFLICT => {
                let error = read_json(response).await;
                assert_conflict_code(&error, "INSUFFICIENT_STOCK");
                saw_shortage |= error["code"] == "INSUFFICIENT_STOCK";
                assert_order::<Pending>(&pool, id, &items, 250).await;
                pending.push(id);
            }
            status => panic!("unexpected response for {id}: {status}"),
        }
    }
    assert!(
        confirmed <= INITIAL,
        "oversold {confirmed} out of {INITIAL}"
    );
    if saw_shortage {
        assert_eq!(
            confirmed, INITIAL,
            "reported a shortage while units remained"
        );
    }
    assert_inventory(&app, &pool, product, INITIAL, confirmed, 0).await;

    for id in pending {
        if confirmed < INITIAL {
            act(&app, id, "confirm").await;
            assert_order::<Confirmed>(&pool, id, &items, 250).await;
            confirmed += 1;
        } else {
            let response = order_action(&app, id, "confirm", StatusCode::CONFLICT).await;
            assert_eq!(read_json(response).await["code"], "INSUFFICIENT_STOCK");
            assert_order::<Pending>(&pool, id, &items, 250).await;
        }
    }
    assert_eq!(confirmed, INITIAL);
    assert_inventory(&app, &pool, product, INITIAL, INITIAL, 0).await;
    let rows = counts(&pool).await;
    assert_eq!((rows.orders, rows.order_items), (20, 20));
}

async fn assert_finished(pool: &PgPool, id: Uuid, action: &str, product: Uuid, quantity: u32) {
    let items = [(product, quantity, 250)];
    let total = 250 * u64::from(quantity);
    match action {
        "cancel" => assert_order::<Cancelled>(pool, id, &items, total).await,
        "complete" => assert_order::<Completed>(pool, id, &items, total).await,
        other => panic!("unexpected action {other}"),
    }
}

// 15. Different quantities catch implementations that count orders instead of units.
#[sqlx::test(migrations = "./migrations")]
#[ignore = "Requires running PostgreSQL"]
async fn concurrent_cancel_and_complete_preserve_inventory(pool: PgPool) {
    const INITIAL: u32 = 40;
    let app = router(&pool);
    let product = stocked_product(&app, "Coffee", 250, INITIAL).await;
    let mut commands = Vec::new();
    let mut quantities = HashMap::new();
    for quantity in 1..=8 {
        let id = create_order(&app, &[(product, quantity)]).await;
        act(&app, id, "confirm").await;
        let action = if quantity % 2 == 0 {
            "complete"
        } else {
            "cancel"
        };
        commands.push((id, action));
        assert!(quantities.insert(id, quantity).is_none());
    }
    assert_inventory(&app, &pool, product, INITIAL, 36, 0).await;

    let mut results = run_batch(&app, &commands).await;
    let mut remaining = Vec::new();
    let mut confirmed = 0;
    let mut completed = 0;
    for (id, action) in commands {
        let response = results.remove(&id).unwrap();
        let quantity = quantities[&id];
        match response.status() {
            StatusCode::NO_CONTENT => {
                assert_empty(response).await;
                assert_finished(&pool, id, action, product, quantity).await;
                if action == "complete" {
                    completed += quantity;
                }
            }
            StatusCode::CONFLICT => {
                assert_eq!(read_json(response).await["code"], "CONFLICT");
                assert_order::<Confirmed>(
                    &pool,
                    id,
                    &[(product, quantity, 250)],
                    250 * u64::from(quantity),
                )
                .await;
                remaining.push((id, action, quantity));
                confirmed += quantity;
            }
            status => panic!("unexpected response for {action} {id}: {status}"),
        }
    }
    assert!(
        remaining.len() < quantities.len(),
        "no operation made progress"
    );
    assert_inventory(&app, &pool, product, INITIAL, confirmed, completed).await;

    // Verify the intermediate state before resolving conflicts sequentially.
    for (id, action, quantity) in remaining {
        act(&app, id, action).await;
        assert_finished(&pool, id, action, product, quantity).await;
    }
    // Even quantities 2 + 4 + 6 + 8 are completed. The other 16 units return.
    assert_inventory(&app, &pool, product, INITIAL, 0, 20).await;
    let rows = counts(&pool).await;
    assert_eq!((rows.orders, rows.order_items), (8, 8));
}
