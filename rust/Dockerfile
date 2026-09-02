# ── build stage ────────────────────────────────────────────────────────────
FROM rust:1.79-slim AS builder
WORKDIR /build

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/

RUN cargo build --release --bin vaults3-server

# ── runtime stage ──────────────────────────────────────────────────────────
FROM debian:bookworm-slim
WORKDIR /app

RUN apt-get update && apt-get install -y ca-certificates libssl3 fuse3 && rm -rf /var/lib/apt/lists/*

COPY --from=builder /build/target/release/vaults3-server /usr/local/bin/vaults3-server
COPY --from=builder /build/crates/server/static /app/static

ENV RUST_LOG=info
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/vaults3-server"]
