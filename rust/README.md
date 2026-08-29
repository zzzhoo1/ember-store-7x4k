# VaultS3 — Rust Rewrite

This directory contains the Rust rewrite of VaultS3 as a Cargo workspace.

## Workspace Crates

| Crate | Description | Status |
|---|---|---|
| `server` | axum HTTP server, routing, config, middleware | ✅ Phase 2 |
| `s3api` | S3 API handlers + SigV4 + XML | ✅ Phase 2 |
| `storage` | Filesystem engine + AES-256-GCM + zstd | ✅ Phase 1 |
| `metadata` | redb KV store (replaces BoltDB) | ✅ Phase 2 |
| `auth` | SigV4 verify + JWT + IAM policy engine | ✅ Phase 1 |
| `cluster` | openraft + xxhash64 consistent-hash ring | 🔲 Phase 6 |
| `cli` | `vaults3-cli` binary (clap) | 🔲 Phase 4 |

## What Works Now

- `PUT /{bucket}` — CreateBucket (name validation: 3-63 chars, lowercase)
- `DELETE /{bucket}` — DeleteBucket
- `HEAD /{bucket}` — HeadBucket
- `GET /` — ListBuckets (XML)
- `PUT /{bucket}/{key}` — PutObject (stores to disk, metadata in redb, ETag)
- `GET /{bucket}/{key}` — GetObject (Range request support)
- `HEAD /{bucket}/{key}` — HeadObject
- `DELETE /{bucket}/{key}` — DeleteObject
- `GET /{bucket}?prefix=&max-keys=` — ListObjectsV2 (XML)
- `POST /{bucket}/{key}?uploads` — CreateMultipartUpload
- `GET /health` — liveness + uptime
- `GET /ready` — readiness
- `GET /metrics` — Prometheus exposition
- Security headers: CSP, HSTS, X-Frame-Options, X-Content-Type-Options
- X-Request-Id on every response
- Graceful shutdown (SIGTERM/SIGINT)
- zstd compression (storage layer)
- AES-256-GCM encryption (storage layer)

## Go → Rust Dependency Map

| Go | Rust |
|---|---|
| `net/http` | `axum` + `tokio` |
| `bbolt` | `redb` |
| `klauspost/compress` (zstd) | `zstd` |
| `hashicorp/raft` | `openraft` (Phase 6) |
| `xxhash/v2` | `xxhash-rust` |
| `AES-256-GCM` | `aes-gcm` |
| `golang.org/x/crypto` | `hmac` + `sha2` |
| `gopkg.in/yaml.v3` | `serde_yaml` |
| `go-fuse/v2` | `fuser` (Phase 9) |
| `go-ldap` | `ldap3` (Phase 9) |

## Build & Run

```bash
cd rust

# Build all crates
cargo build --release

# Run server (default: http://0.0.0.0:9000)
cargo run -p vaults3-server

# Run CLI
cargo run -p vaults3-cli -- bucket list

# Test with AWS CLI
aws s3 mb s3://my-bucket --endpoint-url http://localhost:9000
aws s3 cp README.md s3://my-bucket/ --endpoint-url http://localhost:9000
aws s3 ls s3://my-bucket --endpoint-url http://localhost:9000
```

## Migration Phases

| Phase | Description | Status |
|---|---|---|
| 1 | Scaffold, config, health, stub routes | ✅ Done |
| 2 | Real S3 CRUD wired to storage + metadata | ✅ Done |
| 3 | SigV4 middleware, security headers, graceful shutdown | ✅ Done |
| 4 | Multipart upload, versioning, lifecycle, CLI | 🔲 Next |
| 5 | IAM, bucket policies, rate limiting, presigned URLs | 🔲 |
| 6 | Raft clustering + consistent-hash ring | 🔲 |
| 7 | Erasure coding (reed-solomon-erasure) | 🔲 |
| 8 | Dashboard API + React UI embed | 🔲 |
| 9 | FUSE mount, LDAP, replication, tiering | 🔲 |
