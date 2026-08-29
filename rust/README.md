# VaultS3 — Rust Rewrite

This directory contains the Rust rewrite of VaultS3, structured as a Cargo workspace.

## Workspace Crates

| Crate | Description |
|---|---|
| `server` | HTTP server (axum), routing, config, health, metrics |
| `s3api` | S3-compatible API handlers + SigV4 verification |
| `storage` | Filesystem storage engine + AES-256-GCM encryption + zstd compression |
| `metadata` | Embedded key-value store (redb, replaces BoltDB) |
| `auth` | SigV4 auth, JWT dashboard tokens, IAM policy evaluation |
| `cluster` | Raft consensus (openraft) + consistent-hash ring (xxhash64) |
| `cli` | `vaults3-cli` binary (clap) |

## Go → Rust Dependency Map

| Go | Rust |
|---|---|
| `net/http` | `axum` + `tokio` |
| `bbolt` | `redb` |
| `klauspost/compress` (zstd) | `zstd` |
| `klauspost/reedsolomon` | `reed-solomon-erasure` (TODO) |
| `hashicorp/raft` | `openraft` |
| `xxhash/v2` | `xxhash-rust` |
| `AES-256-GCM` | `aes-gcm` |
| `golang.org/x/crypto` | `hmac` + `sha2` |
| `gopkg.in/yaml.v3` | `serde_yaml` |
| `go-fuse/v2` | `fuser` (TODO) |
| `go-ldap` | `ldap3` (TODO) |

## Build

```bash
cd rust
cargo build --release

# Run server
cargo run -p vaults3-server

# Run CLI
cargo run -p vaults3-cli -- bucket list
```

## Migration Phases

- **Phase 1** ✅ — Project scaffold, config, health, basic S3 routes stub
- **Phase 2** 🔲 — Complete S3 CRUD (PutObject/GetObject with real storage + metadata)
- **Phase 3** 🔲 — SigV4 auth middleware wired end-to-end
- **Phase 4** 🔲 — Multipart upload, versioning, lifecycle
- **Phase 5** 🔲 — IAM, bucket policies, rate limiting
- **Phase 6** 🔲 — Raft clustering + hash ring
- **Phase 7** 🔲 — Erasure coding (reed-solomon-erasure)
- **Phase 8** 🔲 — Dashboard API + React UI embed
- **Phase 9** 🔲 — FUSE mount, LDAP, replication, tiering
