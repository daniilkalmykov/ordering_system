# Build the Rust application.
FROM rust:1-trixie AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock build.rs ./
COPY src/ ./src/
COPY migrations/ ./migrations/
RUN cargo build --release --locked --bin ordering_system

# Run the compiled application.
FROM debian:trixie-slim AS runtime
WORKDIR /app

COPY --from=builder /app/target/release/ordering_system ./ordering_system

ENV SERVER_ADDR=0.0.0.0:3000
EXPOSE 3000
USER 10001:10001
CMD ["./ordering_system"]
