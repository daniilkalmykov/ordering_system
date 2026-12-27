# Concurrent updates and retries

## Stock updates

Confirming an order reserves stock. Cancelling a confirmed order releases the reservation. Completing the order deducts the reserved quantity from inventory. The service commits stock changes and the order status together in a single transaction. If there is insufficient stock for any item, the transaction rolls back all changes made during that attempt.

Before updating stock, `items_in_stock_order` sorts references to the order items by product UUID in ascending order. This ensures that orders with items `[A, B]` and `[B, A]` update the same stock rows in the same order, reducing the risk of deadlocks. The original item order stays intact.

## Transaction isolation and server-side retries

`PostgresDatabase` starts transactions at the `REPEATABLE READ` isolation level. PostgreSQL takes a snapshot when the transaction first accesses data. The transaction sees its own changes. Changes that other transactions commit after the snapshot become visible on the next attempt.

For example, two orders request 7 and 5 units of a product with 10 units available. Both transactions initially read 10. The first reserves 7 units and commits. When the second tries to update the stock row using its original snapshot, PostgreSQL reports a conflict. The service retries in a new transaction, finds only 3 units available, and returns `INSUFFICIENT_STOCK`.

The service retries an operation when it receives `RepositoryError::Conflict` or `TransactionError::Conflict` and the operation allows retries. These errors include PostgreSQL codes `40001` (serialization failure) and `40P01` (deadlock detected). Each attempt starts a new transaction, reads the data again, checks the business rules, and applies the changes.

| Operation | Maximum attempts, including the first |
|---|---:|
| Create an order with an `Idempotency-Key` | 3 |
| Create an order without a key | 1 |
| Confirm, cancel, or complete an order | 3 |

The service waits 5 ms before the second attempt and 10 ms before the third. If the final attempt still encounters a conflict, the API returns HTTP `409` with the error code `CONFLICT`. Business rule violations and `CommitOutcomeUnknown` do not trigger automatic retries.

## Idempotency for `POST /orders`

The client chooses a unique key for each order it intends to create and sends it in the `Idempotency-Key` header from the first attempt onward. The service stores the key, the ordered list of `(product_id, quantity)` pairs, and the order ID in the same transaction as the order. A rollback makes the key available again.

| Key and request details | Result for a valid request |
|---|---|
| The key is available. | On successful creation, the API returns `201 Created` and a new `id`. |
| The key already exists and the products, quantities, and item order match. | The API returns `201 Created` and the original `id` without creating another order. |
| The key already exists and the products, quantities, or item order differ. | The API returns `409 Conflict` with the error code `IDEMPOTENCY_KEY_REUSED`. |

If two requests use the same key concurrently, the first order to commit successfully claims the key. The competing request may initially encounter a transient conflict. On retry, the service compares the requested items with the stored list. If the first transaction rolls back, the second can claim the key.

## Handling a lost commit response

`CommitFailed` means the transaction did not commit. `CommitOutcomeUnknown` means the server cannot determine whether the transaction committed. If the server can still send an HTTP response, the API returns `500` with the error code `COMMIT_OUTCOME_UNKNOWN`.

- **Order creation with a key.** If the client loses the response to `POST /orders`, it can retry with **the same key and the same items in the same order**. If the first request created the order, the service returns the original ID. If the transaction rolled back, the retry can create the order.
- **Order creation without a key.** Adding a key on retry cannot prevent a duplicate if the first request omitted the key. Check the outcome of the original request before retrying.
- **Order confirmation, cancellation, or completion.** The order creation key does not cover these operations. Check the order status before retrying.

## References

- [PostgreSQL 17 — Transaction Isolation](https://www.postgresql.org/docs/17/transaction-iso.html)
- [PostgreSQL 17 — Deadlocks](https://www.postgresql.org/docs/17/explicit-locking.html#LOCKING-DEADLOCKS)
- [PostgreSQL 17 — Serialization Failure Handling](https://www.postgresql.org/docs/17/mvcc-serialization-failure-handling.html)
