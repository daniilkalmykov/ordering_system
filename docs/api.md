# HTTP API

[Quick start](../README.md#quick-start) · [Architecture](architecture.md) · [Transaction behavior](transactions.md)

Base URL for local development is `http://127.0.0.1:3000`. The API has no authentication. Keep the local service bound to the loopback interface.

## Routes

Send JSON with `Content-Type: application/json` for the three creation endpoints. All listed fields are required. Unknown fields are rejected, including extra fields inside order items. Path IDs and `product_id` are UUIDs.

| Method | Path | Input | Success |
| --- | --- | --- | --- |
| GET | `/health` | None | `200`, empty body |
| GET | `/ready` | None | `200`, empty body if the database responds |
| POST | `/products` | `name` (string), `price` (unsigned integer) | `201`, `{"id":"<uuid>"}` |
| GET | `/products` | None | `200`, array of products |
| GET | `/products/{id}` | Product ID | `200`, product with `id`, `name`, `price` and `is_active` |
| POST | `/stocks` | `product_id`, `initial_quantity` | `201`, empty body |
| GET | `/stocks/{id}` | **Product ID** | `200`, `product_id`, `available` and `reserved` |
| POST | `/orders` | `items` array, optional `Idempotency-Key` header | `201`, `{"id":"<uuid>"}`, including a replay |
| POST | `/orders/{id}/confirm` | Pending order ID, no body | `204`, reserves stock |
| POST | `/orders/{id}/complete` | Confirmed order ID, no body | `204`, consumes the reservation |
| POST | `/orders/{id}/cancel` | Pending or confirmed order ID, no body | `204`, releases any reservation |

`/health` checks that the HTTP process responds. `/ready` runs `SELECT 1` with a two-second timeout. A failed or timed-out check returns `503` with an empty body. Neither probe reads the product catalog.

- **Products.** A new product is active. Prices use integer minor units (`u64`). For a currency with two decimal places, `250` represents 2.50. The API carries no currency code. The list has no pagination or guaranteed order.
- **Stock.** Each product can have one stock record. `initial_quantity` is a `u32` and may be zero. The initial reserved quantity is zero.
- **Orders.** Supply at least one item. Each item has a distinct `product_id` and a positive `quantity` (`u32`). The server looks up the price of each active product when creating the order. It checks stock at confirmation. There is no order lookup or order list endpoint.

## Walkthrough

Start the service using the [README](../README.md). Run the following blocks in order in one Bash or Zsh session with `curl` 7.82 or later and `jq`. Each run creates a new product so you can repeat the exercise on a populated database.

### 1. Create a product and give it ten units

```bash
BASE=http://127.0.0.1:3000
PRODUCT_ID=$(curl -fsS --json '{"name":"Coffee","price":250}' \
  "$BASE/products" | jq -er '.id')

curl -fsS "$BASE/products/$PRODUCT_ID" | jq .
curl -fsS -o /dev/null -w 'Create stock: %{http_code}\n' \
  --json "{\"product_id\":\"$PRODUCT_ID\",\"initial_quantity\":10}" \
  "$BASE/stocks"
curl -fsS "$BASE/stocks/$PRODUCT_ID" | jq .
```

Expect `201` for stock creation, then `available: 10` and `reserved: 0`. Use the product ID for subsequent stock reads.

### 2. Create one order and replay the request

```bash
KEY="coffee-$PRODUCT_ID"
BODY=$(jq -nc --arg id "$PRODUCT_ID" \
  '{items:[{product_id:$id,quantity:3}]}')

ORDER_ID=$(curl -fsS -H "Idempotency-Key: $KEY" \
  --json "$BODY" "$BASE/orders" | jq -er '.id')
REPLAY_ID=$(curl -fsS -H "Idempotency-Key: $KEY" \
  --json "$BODY" "$BASE/orders" | jq -er '.id')

printf 'Original %s\nReplay   %s\n' "$ORDER_ID" "$REPLAY_ID"
test "$ORDER_ID" = "$REPLAY_ID"
curl -fsS "$BASE/stocks/$PRODUCT_ID" | jq .
```

Both responses return `201` and the same order ID. The order is still pending, so all ten units remain available.

### 3. Try to change the quantity under the same key

```bash
CHANGED=$(printf '%s' "$BODY" | jq -c '.items[0].quantity = 4')
curl -sS -w '\nHTTP %{http_code}\n' -H "Idempotency-Key: $KEY" \
  --json "$CHANGED" "$BASE/orders"
```

Expect `409 Conflict`. This command omits `curl -f` so you can inspect the error body.

```json
{
  "code": "IDEMPOTENCY_KEY_REUSED",
  "message": "Idempotency key already used for a different order"
}
```

### 4. Confirm and complete the original order

```bash
curl -fsS -X POST -o /dev/null -w 'Confirm: %{http_code}\n' \
  "$BASE/orders/$ORDER_ID/confirm"
curl -fsS "$BASE/stocks/$PRODUCT_ID" | jq .

curl -fsS -X POST -o /dev/null -w 'Complete: %{http_code}\n' \
  "$BASE/orders/$ORDER_ID/complete"
curl -fsS "$BASE/stocks/$PRODUCT_ID" | jq .
```

Both actions return `204`. Confirmation moves three units into the reservation. Completion removes those three units from inventory.

| After | Available | Reserved | Total on hand |
| --- | ---: | ---: | ---: |
| Create or replay | 10 | 0 | 10 |
| Confirm | 7 | 3 | 10 |
| Complete | 7 | 0 | 7 |

### 5. Confirm and cancel a second order

```bash
SECOND_ID=$(curl -fsS -H "Idempotency-Key: second-$KEY" \
  --json "$BODY" "$BASE/orders" | jq -er '.id')

for action in confirm cancel; do
  curl -fsS -X POST -o /dev/null -w "$action: %{http_code}\n" \
    "$BASE/orders/$SECOND_ID/$action"
  curl -fsS "$BASE/stocks/$PRODUCT_ID" | jq .
done
```

The first read shows 4 available and 3 reserved. Cancellation restores 7 available and 0 reserved. Cancelling a pending order would leave both counters unchanged.

## Retrying a request

Choose a unique `Idempotency-Key` **before the first** `POST /orders` and keep it with the request. Send a single header value of 1–255 bytes. Use printable ASCII and include at least one non-whitespace character. Duplicate header values are rejected. Keys are case-sensitive, shared across clients and stored without an expiry policy.

| Situation | What to do |
| --- | --- |
| A keyed create timed out or returned `COMMIT_OUTCOME_UNKNOWN` | Resend the same key and the same ordered items. A committed order returns its original ID. A rolled-back attempt leaves the key free. |
| An existing key returns `IDEMPOTENCY_KEY_REUSED` | Check the original product IDs, quantities and item order. Use a new key only for a new purchase. |
| A create without a key lost its response | Check persisted records before resubmitting. Adding a key afterwards cannot identify the first attempt. |
| A confirm, complete or cancel response was lost | Inspect the stored order status before retrying. These routes do not use the key. A stock count alone cannot identify which order changed it. |

Request matching compares the parsed sequence of `(product_id, quantity)` pairs. JSON whitespace and object field order do not affect it. Reordering the array does. A replay returns the original ID even if the order has since been completed or cancelled.

## Errors

Application errors use a JSON object with `code` and `message`. Branch on `code`. Router responses such as an unknown route or an unsupported method, and the readiness probe, can return an empty body.

| HTTP | Code | Meaning |
| --- | --- | --- |
| 400 | `INVALID_REQUEST` | Malformed JSON, malformed path UUID or invalid idempotency header |
| 404 | `PRODUCT_NOT_FOUND`, `STOCK_NOT_FOUND` | The referenced product or stock record is missing |
| 409 | `ALREADY_EXISTS` | A record already exists, for example stock for this product |
| 409 | `PRODUCT_INACTIVE` | An order item references an inactive product |
| 409 | `INSUFFICIENT_STOCK`, `INSUFFICIENT_RESERVED` | Available or reserved units cannot cover the action |
| 409 | `ORDER_NOT_PENDING_OR_NOT_FOUND` | Confirmation requires an existing pending order |
| 409 | `ORDER_NOT_CONFIRMED_OR_NOT_FOUND` | Completion requires an existing confirmed order |
| 409 | `ORDER_NOT_CANCELLABLE_OR_NOT_FOUND` | Cancellation requires an existing pending or confirmed order |
| 409 | `IDEMPOTENCY_KEY_REUSED` | The same key identifies different items |
| 409 | `CONFLICT` | A transaction conflict remained after the permitted attempts |
| 413 | `PAYLOAD_TOO_LARGE` | Request body exceeds the accepted limit |
| 415 | `UNSUPPORTED_MEDIA_TYPE` | The endpoint expects a JSON content type |
| 422 | `INVALID_JSON_DATA` | JSON has an unknown or missing field, an invalid body UUID or an incompatible type or range |
| 422 | `EMPTY_ORDER`, `ZERO_QUANTITY`, `DUPLICATE_ITEMS` | An order violates an item rule |
| 422 | `MONEY_OVERFLOW` | A line or order total exceeds the monetary range |
| 422 | `INVALID_PRODUCT_NAME` | Product name contains a null character |
| 500 | `INTERNAL_SERVER_ERROR` | Internal failure, including invalid stored data or a known commit failure |
| 500 | `COMMIT_OUTCOME_UNKNOWN` | The server could not establish whether the write committed |
| 503 | `SERVICE_UNAVAILABLE` | Storage access or transaction startup failed |

See the [router](../src/presentation/http/router.rs), [request and response types](../src/presentation/http/dto) and [error mapping](../src/presentation/http/errors/conversions.rs) for the implementation.
