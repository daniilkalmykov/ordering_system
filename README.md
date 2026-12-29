# Ordering System

[![Rust CI](https://github.com/daniilkalmykov/ordering_system/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/daniilkalmykov/ordering_system/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A Rust HTTP service for managing products, stock reservations and orders. Built with Axum, Tokio, SQLx and PostgreSQL 17.

An order can contain several products. If the first product is available but the last one is sold out, confirmation rolls back the entire reservation. If a client loses the response to a keyed order creation, it can repeat the request and recover the original order ID.

[Quick start](#quick-start) · [API walkthrough](docs/api.md#walkthrough) · [Architecture](docs/architecture.md) · [Transactions and retries](docs/transactions.md)

## How orders work

| Action | Result | Effect on stock |
| --- | --- | --- |
| Create | Pending | Capture current unit prices. Leave stock untouched. |
| Confirm | Pending → Confirmed | Reserve all requested units in one transaction. |
| Complete | Confirmed → Completed | Consume the reserved units. |
| Cancel | Pending or Confirmed → Cancelled | Release any units reserved by this order. |

Rust's typestate pattern restricts which transitions can be called on an order. Each write runs inside a Unit of Work. PostgreSQL detects competing updates, and eligible operations retry from a fresh snapshot. The optional `Idempotency-Key` header protects `POST /orders` against duplicate creation.

## Quick start

Use Git, Docker with Compose v2 and `curl` 7.82 or later. Run these commands in Bash or Zsh. The local stack publishes the API on `127.0.0.1:3000` and PostgreSQL on `127.0.0.1:5433`.

```bash
git clone https://github.com/daniilkalmykov/ordering_system.git
cd ordering_system
```

From the repository root, create a local configuration using the development password in [compose.yaml](compose.yaml). This keeps an existing `.env` intact.

```bash
if [ ! -f .env ]; then
  sed 's/your_password/ordering_dev/g' .env.example > .env
fi

docker compose config --quiet
docker compose up -d --build --wait
```

The API runs [embedded migrations](migrations) before it starts listening. Wait for readiness, then read the product catalog.

```bash
curl -fsS --retry 10 --retry-delay 1 --retry-all-errors --max-time 5 \
  -o /dev/null -w 'Readiness: %{http_code}\n' http://127.0.0.1:3000/ready
curl -fsS http://127.0.0.1:3000/products
```

Expect `Readiness: 200` and `[]` on a fresh database. Follow the [five-step walkthrough](docs/api.md#walkthrough) to create a product, reserve three units and compare completion with cancellation.

### Logs and shutdown

```bash
docker compose ps
docker compose logs --tail=50 api
```

When finished, run `docker compose down`. PostgreSQL keeps its data in the named `postgres_data` volume across restarts. The supplied credentials are for local development only. The HTTP API has no authentication.

### Use a published image

The [container package](https://github.com/users/daniilkalmykov/packages/container/package/ordering-system) supports Linux on AMD64 and ARM64. To try the release candidate, prepare `.env` as above and use this override in place of the build command. It leaves `compose.yaml` unchanged.

```bash
docker compose -f compose.yaml -f - up -d --no-build --wait <<'YAML'
services:
  api:
    image: ghcr.io/daniilkalmykov/ordering-system:0.1.0-rc.1
YAML
```

Run the same readiness check as above. To return to a local build, run `docker compose up -d --build --wait`.

## Configuration

The binary reads process environment variables. Compose reads `.env` from the repository root. Use [`.env.example`](.env.example) as the template for both launch modes.

| Variable | Default or local value | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | Required, no default | Connection string for the binary. A local Cargo run connects to `localhost:5433`. |
| `DOCKER_DATABASE_URL` | Required by Compose | Compose passes this value to the API as `DATABASE_URL`. Inside the network, PostgreSQL is at `postgres:5432`. |
| `SERVER_ADDR` | `127.0.0.1:3000` | Listen address. Compose sets `0.0.0.0:3000` inside the container. |
| `DB_MAX_CONNECTIONS` | `10` | Maximum pool size, a positive integer |
| `DB_ACQUIRE_TIMEOUT_SECS` | `5` | Seconds to wait for a pool connection, a positive integer. Has to be between 1 and 3600. |
| `LOG_LEVEL` | `info` | `trace`, `debug`, `info`, `warn` or `error`, case-insensitive |

If PostgreSQL reports `28P01`, check both URLs against the password used to initialize the current volume. Changing `POSTGRES_PASSWORD` in Compose does not reset the password of an existing database role.

## Local Rust development

Use the Rust toolchain pinned in [CI](.github/workflows/ci.yml) to match the compiler diagnostics in the compile-fail tests. Start from the repository root with the local `.env` created above. Stop the containerized API first to free port 3000.

```bash
rustup toolchain install 1.101.0 --profile minimal --component rustfmt,clippy
export RUSTUP_TOOLCHAIN=1.101.0

docker compose stop api
docker compose up -d --wait postgres
set -a
. ./.env
set +a

cargo run --locked
```

Only source a trusted, shell-compatible `.env`. The application loads migrations at build time. After adding a migration, rebuild the binary or image so it includes the new SQL. Stop the local server with Ctrl+C.

## Tests

For a quick check without PostgreSQL, run `cargo test --locked`. Database-dependent tests are marked `#[ignore]`. To run the same checks as CI, keep PostgreSQL running and use the shell where you exported `DATABASE_URL`. Use a dedicated development or test instance. SQLx needs permission to create test databases.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --no-fail-fast -- --include-ignored
```

The [test suite](tests) covers domain rules, compile-time restrictions, fault injection, HTTP responses and PostgreSQL behavior under concurrent writes. The [architecture guide](docs/architecture.md#runtime-and-verification) links individual guarantees to their tests.

## CI and releases

[GitHub Actions](.github/workflows/ci.yml) checks formatting, runs Clippy and executes the full suite against PostgreSQL. After these checks pass, a Compose smoke test calls `/health`, `/ready` and `/products`.

Ordinary builds run the smoke test on AMD64. Release tags such as `v1.2.3` and `v1.2.3-rc.1` also run it on a native ARM64 runner. The publish job loads the images saved from the running containers after both checks pass and publishes a multi-platform image to GHCR. The image tag omits the leading `v`.

## License

[MIT](LICENSE)
