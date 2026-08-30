# VaultS3 Erasure Coding

## Overview

VaultS3 implements Reed-Solomon erasure coding from scratch over GF(2⁸)
(Galois Field with 256 elements), using a Cauchy encoding matrix.

Default configuration: **RS(4, 2)** — 4 data shards + 2 parity shards.

## Properties

| Property | Value |
|---|---|
| Default config | RS(4, 2) — 6 total shards |
| Fault tolerance | Any 2 of 6 nodes can fail |
| Storage overhead | 6/4 = 1.5× (vs 3× for RF=3) |
| Min nodes required | 6 |
| Recovery threshold | Any 4 of 6 shards sufficient |
| GF field | GF(2⁸), poly 0x11d |
| Encoding matrix | Cauchy (always invertible) |

## Encoding

```
Original object (N bytes)
    │
    ▼  split into 4 equal chunks
┌───────┐ ┌───────┐ ┌───────┐ ┌───────┐
│ D0    │ │ D1    │ │ D2    │ │ D3    │   ← data shards
└───────┘ └───────┘ └───────┘ └───────┘
    │         │         │         │
    └─────────┴─────────┴────── GF(256) Cauchy matrix multiply
                                   │
                         ┌─────────┴─────────┐
                       ┌─────┐           ┌─────┐
                       │ P0  │           │ P1  │  ← parity shards
                       └─────┘           └─────┘
```

## Reconstruction

When up to 2 shards are missing:
1. Select any 4 available shards
2. Extract the 4×4 sub-matrix of the encoding matrix for those rows
3. Invert it using Gaussian elimination over GF(256)
4. Multiply the inverse by the 4 known shard columns → recover all 4 data shards
5. Re-derive parity shards

## Shard Distribution

Each shard is placed on a distinct node via the consistent-hash ring.
The ring guarantees that `get_nodes(key, 6)` returns 6 distinct physical
nodes, so no two shards of the same object share a node.

## Internal API

```
PUT    /internal/shards/{object_id}/{index}   store shard
GET    /internal/shards/{object_id}/{index}   retrieve shard
DELETE /internal/shards/{object_id}/{index}   delete shard
```

## Storage Efficiency

```
Traditional RF=3:  3.0× overhead
RS(4,2):           1.5× overhead  ← VaultS3 default
RS(6,3):           1.5× overhead, tolerates 3 failures
RS(10,4):          1.4× overhead, tolerates 4 failures
```
