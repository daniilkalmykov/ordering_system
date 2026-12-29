# Architecture

[README](../README.md) · [HTTP API](api.md) · [Concurrent updates and retries](transactions.md)

An order can contain several products. A successful confirmation reserves every item and changes the order to `Confirmed` in a single transaction. If even one item is unavailable, the order stays `Pending` and the attempt leaves all stock records unchanged.

Three parts of the system enforce this rule. Rust restricts the transitions available on an order value. The application decides which stock operations belong to a transition. PostgreSQL commits those operations together and detects conflicting updates.

## Order lifecycle

```mermaid
stateDiagram-v2
    direction TB
    [*] --> Pending
    Pending --> Confirmed: Confirm
    Pending --> Cancelled: Cancel
    Confirmed --> Completed: Complete
    Confirmed --> Cancelled: Cancel
    Completed --> [*]
    Cancelled --> [*]
```

[`Order<State>`](../src/domain/orders/order.rs) carries its state through `PhantomData`. The public transition methods consume `self`. Calling `confirm()` on an `Order<Pending>` gives the caller an `Order<Confirmed>`, which exposes `complete()` and `cancel()`. A pending order has no `complete()` method. The sealed `Status` trait limits which states external code can introduce.

The compiler can check the methods available on a Rust value. A request arrives with just a UUID, so the application still has to check the stored state. For example, `find_by_id::<Pending>` filters by both ID and status. If no row matches, confirmation returns `ORDER_NOT_PENDING_OR_NOT_FOUND`.

For each item with quantity `q`, [`Stock`](../src/domain/stock_system/stock.rs) applies the following changes.

| Operation | Order transition | Available | Reserved |
| --- | --- | ---: | ---: |
| Create | New → Pending | 0 | 0 |
| Confirm | Pending → Confirmed | −q | +q |
| Cancel | Pending → Cancelled | 0 | 0 |
| Cancel | Confirmed → Cancelled | +q | −q |
| Complete | Confirmed → Completed | 0 | −q |

The numbers are deltas. Only completion reduces the total units on hand. Order creation captures unit prices in integer minor units. Checked multiplication and addition reject overflow. An order must contain at least one item, with a positive quantity and a unique product ID on each line.

## Following a confirmation

The handler parses the UUID, gets a database handle from `AppState` and calls [`ConfirmOrderUseCase`](../src/application/use_cases/orders/confirm_order_use_case.rs). The example below shows one attempt with two products, A and B, in ascending UUID order.

```mermaid
sequenceDiagram
    participant H as HTTP handler
    participant U as ConfirmOrderUseCase
    participant T as Unit of Work
    participant P as PostgreSQL
    H->>U: Confirm order
    U->>T: Begin
    T->>P: BEGIN ISOLATION LEVEL REPEATABLE READ
    U->>T: Load pending order
    T->>P: Read order and items
    U->>T: Read A and store reservation
    T->>P: Read and update A
    U->>T: Load B
    T->>P: Read B
    alt B has enough stock
        U->>T: Store reservation for B and confirm order
        T->>P: Write B and order
        U->>T: Commit
        T->>P: Check transaction and commit
        P-->>T: Commit acknowledged
        T-->>U: Success
        U-->>H: Success (HTTP 204)
    else B has insufficient stock
        U->>T: Drop uncommitted work
        T->>P: Roll back changes including A
        U-->>H: Insufficient stock (HTTP 409)
    end
```

Suppose A has 10 available and B has 2. The order requests 5 of each. The first update leaves A with 5 available and 5 reserved inside the transaction. Reserving B then fails. The early return drops the uncommitted Unit of Work. A fresh read sees A at 10 available, B at 2 and both reservations at zero.

The [PostgreSQL transaction tests](../tests/postgres_transaction_tests.rs) cover rollback after partial writes and visibility from a second connection. The [failure tests](../tests/confirm_order_failure_tests.rs) also inject errors at specific repository calls.

## Code map

| Location | Responsibility |
| --- | --- |
| [`src/domain`](../src/domain) | Order transitions, stock arithmetic, products, IDs and money |
| [`src/application/ports`](../src/application/ports) | Traits for readers, repositories, idempotency keys and transactions |
| [`src/application/use_cases`](../src/application/use_cases) | Commands, queries, business operation boundaries and retry policy |
| [`src/infrastructure`](../src/infrastructure) | In-memory repositories and transactions for deterministic tests |
| [`src/postgres`](../src/postgres) | SQLx sessions, row conversion, PostgreSQL repositories and transaction error mapping |
| [`src/presentation/http`](../src/presentation/http) | Axum routing, request parsing, response bodies, status codes and logging |
| [`src/main.rs`](../src/main.rs) | Configuration, tracing, connection pool, migrations and server lifetime |

The application depends on traits. Both storage adapters implement them. The HTTP handlers obtain a PostgreSQL adapter from the shared application state.

### Reads and writes

For a query such as `GET /stocks/{id}`, the handler passes a stock reader to the use case. [`ReadDatabase`](../src/application/ports/read_database.rs) exposes these readers without opening an application transaction.

For a write, [`Database::begin`](../src/application/ports/database.rs) returns a [`UnitOfWork`](../src/application/ports/unit_of_work.rs). All reads that inform the write use this transaction's repositories. A pool query at this point could use a different connection and miss changes already made by the operation.

| Detail | In memory | PostgreSQL |
| --- | --- | --- |
| Start | Clone the repositories and borrow the database mutably | Start a `REPEATABLE READ` transaction on one pooled connection |
| Reads inside the operation | See the working copies | See the transaction snapshot and its own writes |
| Commit | Replace the database repositories with the working copies | Commit the SQL transaction |
| Rollback or early return | Discard the working copies | Roll back explicitly or let SQLx start rollback on drop |

The generic associated type `Database::Transaction<'a>` lets the [in-memory implementation](../src/infrastructure/transactions/in_memory_database.rs) borrow its database for the lifetime of a transaction. The [PostgreSQL implementation](../src/postgres/transactions/postgres_database.rs) owns a transaction obtained from its pool. Both `commit(self)` and `rollback(self)` consume the Unit of Work, so the same value cannot be reused.

### Sharing one PostgreSQL connection

[`PostgresSession`](../src/postgres/session.rs) gives the same repository code two ways to acquire a connection. The pool variant checks out a connection for a standalone operation. The transaction variant locks an `Arc<tokio::sync::Mutex<Transaction>>` shared by the order, product and stock repositories.

The mutex serializes access to this one SQLx transaction. Other requests can run on other connections. PostgreSQL coordinates writes across those connections.

[`PostgresUnitOfWork`](../src/postgres/transactions/postgres_unit_of_work.rs) drops its repositories before taking ownership of the transaction with `Arc::into_inner` and `Mutex::into_inner`. The [order repository](../src/postgres/repositories/order_repository.rs) groups order and item writes in a nested transaction. Inside an existing transaction this uses a savepoint. Releasing it still leaves the outer Unit of Work in control of the final commit.

## Persistence and concurrency

The [initial migration](../migrations/0001_initial_schema.sql) defines `products`, `stocks`, `orders` and `order_items`. Stock is keyed by product ID. Order lines store quantity, unit price and original position. A unique position within each order preserves the original item sequence. The repository reads with `ORDER BY position`.

Two different orderings matter here.

- **Customer order.** The item sequence is part of the request identity. The [second migration](../migrations/0002_order_creation_keys.sql) records ordered arrays of product IDs and quantities against a unique key and the proposed order ID. A deferred foreign key lets the service claim the key first and verifies the referenced order at commit. A rollback frees the key.
- **Stock write order.** [`items_in_stock_order`](../src/application/use_cases/orders/mod.rs) sorts references by product UUID before updating stock. Two orders that list the same products in opposite orders therefore touch their stock rows in the same order, reducing the risk of a deadlock. The stored item sequence stays intact.

A concurrent writer can still invalidate a snapshot. The service retries a serialization failure (`40001`) or deadlock (`40P01`) by starting a fresh transaction, rereading the order and stock, and checking the rules again. Keyed order creation and all three order actions allow up to three attempts, with waits of 5 ms and 10 ms. Unkeyed creation runs once. See [the worked example](transactions.md#transaction-isolation-and-server-side-retries).

### What happens at commit

Before sending `COMMIT`, the Unit of Work runs `SELECT 1` on the transaction. This catches an already-aborted transaction whose `COMMIT` could otherwise finish as a rollback without SQLx exposing that distinction. Deferred constraints can still fail during commit.

| Outcome | Application behavior |
| --- | --- |
| The pre-commit check fails or PostgreSQL reports a class `23` integrity violation at commit | Return `CommitFailed`. The operation did not commit. |
| PostgreSQL reports a serialization failure or deadlock at commit | Return `Conflict` and apply the operation's retry policy. |
| The commit result cannot be established | Return `CommitOutcomeUnknown` and stop automatic retries. The database may have committed before the connection failed. |

The [error mapping](../src/postgres/error_mapping.rs) deliberately treats unclassified commit errors as uncertain. For a keyed order creation, the client can [replay the original request](api.md#retrying-a-request) to recover the ID.

## Runtime and verification

The binary loads configuration, connects to PostgreSQL and runs embedded migrations before binding the listener. Request logs use route templates such as `/orders/{id}/confirm` and include method, status and elapsed milliseconds. On Ctrl+C or Unix `SIGTERM`, Axum stops accepting new connections and lets active requests finish. The binary then closes the pool.

| Question | Where to look |
| --- | --- |
| Can a caller complete a pending order or reuse a consumed transaction? | [Compile-fail cases](../tests/compile_fail_tests) |
| Does a retry restart the whole operation? | [Reliability tests](../tests/order_reliability_tests.rs) |
| Do permutations of order items produce the same stock write order? | [PostgreSQL write-order tests](../tests/postgres_stock_write_order_tests.rs) |
| Can duplicate requests create two orders? | [Idempotency tests](../tests/create_order_idempotency_tests.rs) |
| What does a client receive on invalid input? | [HTTP tests](../tests/http_api_tests) |
