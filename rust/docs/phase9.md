# Phase 9: FUSE / LDAP / Cross-Region Replication / Storage Tiering

## FUSE Mount (`crates/fuse`)

Mount any VaultS3 bucket as a local filesystem:

```bash
vaults3-fuse --bucket my-bucket --mountpoint /mnt/s3 --endpoint https://vaults3.local:8080
```

| FUSE op | Maps to |
|---|---|
| `lookup` | GET /{bucket}/{key} — check existence, get size |
| `read` | GET /{bucket}/{key} — stream bytes |
| `write` | read-modify-write via PUT |
| `create` | PUT empty object |
| `unlink` | DELETE /{bucket}/{key} |
| `readdir` | flat listing of bucket root |

## LDAP Authentication (`crates/ldap`)

4-step flow:
1. Service-account bind (verify LDAP connectivity)
2. User DN search using configurable filter (e.g. `(sAMAccountName={username})`)
3. Bind as user to verify password
4. Collect `memberOf` groups → map to IAM roles

Group → Role mapping:

| LDAP group prefix | VaultS3 role |
|---|---|
| `vaults3-admin` | admin |
| `vaults3-rw` | readwrite |
| `vaults3-ro` | readonly |
| (no match) | readonly (default) |

## Cross-Region Replication (`crates/replication`)

- Per-bucket rules with optional key prefix filter
- Fan-out to N target regions on every PUT/DELETE
- Async queue with exponential backoff (2^n seconds, max 5 min, 10 attempts)
- Background worker drains queue every 5 seconds

## Storage Tiering (`crates/tiering`)

4 tiers:

| Tier | Storage | Use case |
|---|---|---|
| HOT | NVMe / local SSD | Frequently accessed |
| WARM | HDD / network block | Infrequent access |
| COLD | Remote S3-compat | Archival, rarely accessed |
| GLACIER_ARCHIVE | Tape / deep cold | Long-term compliance |

Transition triggers:
- `days_since_last_access` — idle objects move down the tier ladder
- `days_since_creation` — age-based archival
- Scanner runs every 6 hours
