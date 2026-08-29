# VaultS3 Cluster Design

## Overview

VaultS3 uses a two-layer distributed architecture:

```
┌───────────────────────────────────────────────────────────┐
│  Client (AWS CLI / SDK)                              │
└───────────────────────────┬──────────────────────────────┘
                           │
              ──────────┴──────────
             ┌─────────────────────┐
             │   Raft Leader Node  │  ← metadata consensus
             └─────────────────────┘
                 │           │
        ────────┴──      ───┴────────
       ┌─────────┐  ┌─────────┐
       │ Follower │  │ Follower │  ← replicated log
       └─────────┘  └─────────┘
```

## Layer 1: Raft Consensus (Metadata)

All metadata mutations (PutObject, DeleteObject, CreateBucket) are
proposed as log entries to the Raft leader and replicated to a quorum
before acknowledging success to the client.

### Log Entry Commands
- `PutObject { bucket, key, meta_json }`
- `DeleteObject { bucket, key }`
- `CreateBucket { name }`
- `DeleteBucket { name }`
- `NoOp` (leader heartbeat commit)

### Election
- Election timeout: 300 ms (randomised ± 150 ms on retry)
- Heartbeat interval: 100 ms
- Quorum: majority (floor(N/2) + 1)

## Layer 2: Consistent Hash Ring (Object Data)

Object bytes are routed and replicated using a consistent-hash ring
backed by xxhash64 with 150 virtual nodes per physical node.

### Replication Factor
Default `RF=3`: the primary node writes locally, then fires async PUT
to the next 2 distinct nodes on the ring.

### Ring Operations
| Operation | Description |
|---|---|
| `add_node(node)` | Inserts 150 virtual slots |
| `remove_node(id)` | Removes 150 virtual slots; keys migrate on next write |
| `get_node(key)` | Returns primary node for key (clockwise walk) |
| `get_nodes(key, n)` | Returns n distinct nodes for replication |

## Node Join / Leave

1. New node registers via `PUT /raft/append` from the leader.
2. Leader appends `AddNode` entry; all nodes update their local ring.
3. On leave, leader appends `RemoveNode`; background re-replication fills
   the gap (Phase 7: erasure coding replaces this).

## API Endpoints (Internal)

| Method | Path | Description |
|---|---|---|
| POST | `/raft/vote` | RequestVote RPC |
| POST | `/raft/append` | AppendEntries RPC |
| GET | `/raft/status` | Node role + term + commit index |
