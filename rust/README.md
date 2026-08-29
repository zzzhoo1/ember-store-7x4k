# VaultS3 — Rust Rewrite

Cargo workspace rewriting the Go VaultS3 server in Rust.

## Workspace Crates

| Crate | Description | Status |
|---|---|---|
| `server` | axum HTTP server, routing, config, middleware | ✅ |
| `s3api` | S3 API handlers, SigV4, XML, versioning, lifecycle | ✅ |
| `storage` | Filesystem engine + AES-256-GCM + zstd | ✅ |
| `metadata` | redb KV (replaces BoltDB) — full CRUD + versions + multipart + lifecycle | ✅ |
| `auth` | SigV4 verify + JWT + IAM policy engine | ✅ |
| `cluster` | openraft stub + xxhash64 ring | 🔲 Phase 6 |
| `cli` | `vaults3-cli` binary — bucket + object commands | ✅ |

## Implemented S3 Operations

| Operation | Endpoint | Status |
|---|---|---|
| ListBuckets | `GET /` | ✅ |
| CreateBucket | `PUT /{bucket}` | ✅ |
| DeleteBucket | `DELETE /{bucket}` | ✅ |
| HeadBucket | `HEAD /{bucket}` | ✅ |
| ListObjectsV2 | `GET /{bucket}?prefix=&max-keys=` | ✅ |
| PutObject | `PUT /{bucket}/{key}` | ✅ |
| GetObject | `GET /{bucket}/{key}` (+ Range) | ✅ |
| HeadObject | `HEAD /{bucket}/{key}` | ✅ |
| DeleteObject | `DELETE /{bucket}/{key}` | ✅ |
| CreateMultipartUpload | `POST /{bucket}/{key}?uploads` | ✅ |
| UploadPart | `PUT /{bucket}/{key}?partNumber=N&uploadId=X` | ✅ |
| CompleteMultipartUpload | `POST /{bucket}/{key}?uploadId=X` | ✅ |
| AbortMultipartUpload | `DELETE /{bucket}/{key}?uploadId=X` | ✅ |
| ListMultipartUploads | `GET /{bucket}?uploads` | ✅ |
| PutBucketVersioning | `PUT /{bucket}?versioning` | ✅ |
| GetBucketVersioning | `GET /{bucket}?versioning` | ✅ |
| ListObjectVersions | `GET /{bucket}?versions` | ✅ |
| PutLifecycle | `PUT /{bucket}?lifecycle` | ✅ |
| GetLifecycle | `GET /{bucket}?lifecycle` | ✅ |
| DeleteLifecycle | `DELETE /{bucket}?lifecycle` | ✅ |
| Health / Ready | `GET /health` `/ready` | ✅ |
| Prometheus Metrics | `GET /metrics` | ✅ |

## Build & Test

```bash
cd rust
cargo build --release

# Run server
cargo run -p vaults3-server

# CLI usage
cargo run -p vaults3-cli -- info
cargo run -p vaults3-cli -- bucket list
cargo run -p vaults3-cli -- bucket create my-bucket
cargo run -p vaults3-cli -- object put my-bucket README.md ./README.md
cargo run -p vaults3-cli -- object ls my-bucket
cargo run -p vaults3-cli -- object get my-bucket README.md ./downloaded.md
cargo run -p vaults3-cli -- object rm my-bucket README.md

# AWS CLI (no-sign for dev)
aws s3 mb s3://test --endpoint-url http://localhost:9000 --no-sign-request
aws s3 cp file.txt s3://test/ --endpoint-url http://localhost:9000 --no-sign-request
aws s3 ls s3://test --endpoint-url http://localhost:9000 --no-sign-request
```

## Migration Phases

| Phase | Description | Status |
|---|---|---|
| 1 | Scaffold, config, health, stub routes | ✅ |
| 2 | Real S3 CRUD wired to storage + metadata | ✅ |
| 3 | SigV4 middleware, security headers, graceful shutdown | ✅ |
| 4 | Multipart upload, versioning, lifecycle, CLI | ✅ |
| 5 | IAM, bucket policies, rate limiting, presigned URLs | 🔲 |
| 6 | Raft clustering + consistent-hash ring | 🔲 |
| 7 | Erasure coding | 🔲 |
| 8 | Dashboard API + React embed | 🔲 |
| 9 | FUSE, LDAP, replication, tiering | 🔲 |
