//! Dashboard REST API
//!
//! GET /dash/overview       — full snapshot
//! GET /dash/cluster        — Raft status
//! GET /dash/storage        — storage stats
//! GET /dash/metrics?n=60   — last N throughput samples
//! GET /dash/buckets        — bucket list
//! GET /dash/audit?limit=50 — audit log
//! GET /dash/ws             — WebSocket live feed

use axum::{
    extract::{Query, State, WebSocketUpgrade},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use crate::{
    metrics::MetricsStore,
    models::*,
    ws::live_ws,
};

#[derive(Clone)]
pub struct DashState { pub metrics: Arc<MetricsStore> }

#[derive(Deserialize)] pub struct MetricsQuery { pub n: Option<usize> }
#[derive(Deserialize)] pub struct AuditQuery   { pub limit: Option<usize> }

pub fn dashboard_router(state: DashState) -> Router {
    Router::new()
        .route("/dash/overview", get(overview))
        .route("/dash/cluster",  get(cluster))
        .route("/dash/storage",  get(storage))
        .route("/dash/metrics",  get(metrics))
        .route("/dash/buckets",  get(buckets))
        .route("/dash/audit",    get(audit))
        .route("/dash/ws",       get(ws_handler))
        .with_state(state)
}

async fn overview(State(s): State<DashState>) -> impl IntoResponse {
    Json(DashboardOverview {
        cluster:     stub_cluster(),
        storage:     stub_storage(),
        throughput:  s.metrics.latest().unwrap_or_else(stub_throughput),
        top_buckets: stub_buckets(),
    })
}
async fn cluster(_: State<DashState>) -> impl IntoResponse { Json(stub_cluster()) }
async fn storage(_: State<DashState>) -> impl IntoResponse { Json(stub_storage()) }
async fn metrics(State(s): State<DashState>, Query(q): Query<MetricsQuery>) -> impl IntoResponse {
    Json(s.metrics.recent(q.n.unwrap_or(60).min(3600)))
}
async fn buckets(_: State<DashState>) -> impl IntoResponse { Json(stub_buckets()) }
async fn audit(_: State<DashState>, Query(q): Query<AuditQuery>) -> impl IntoResponse {
    Json(stub_audit(q.limit.unwrap_or(50).min(500)))
}
async fn ws_handler(State(s): State<DashState>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |sock| live_ws(sock, s.metrics))
}

// ── stubs ──────────────────────────────────────────────────────────────────
fn stub_cluster() -> ClusterStatus {
    ClusterStatus {
        node_id: "node-1".into(), role: "leader".into(),
        term: 42, commit_index: 1337, healthy: true, uptime_secs: 86_400,
        peers: vec![
            PeerInfo { id: "node-2".into(), addr: "10.0.0.2:8080".into(), healthy: true,  latency_ms: 3   },
            PeerInfo { id: "node-3".into(), addr: "10.0.0.3:8080".into(), healthy: true,  latency_ms: 5   },
            PeerInfo { id: "node-4".into(), addr: "10.0.0.4:8080".into(), healthy: false, latency_ms: 999 },
        ],
    }
}
fn stub_storage() -> StorageStats {
    StorageStats { total_objects: 1_234_567, total_bytes: 42_949_672_960,
                   bucket_count: 12, shard_count: 7_407_402, used_pct: 68.4 }
}
fn stub_throughput() -> ThroughputMetrics {
    ThroughputMetrics { timestamp: Utc::now(), reads_per_sec: 312.0, writes_per_sec: 48.0,
                        bytes_in: 2_097_152, bytes_out: 8_388_608,
                        p50_ms: 2.1, p95_ms: 8.4, p99_ms: 24.0 }
}
fn stub_buckets() -> Vec<BucketSummary> {
    vec![
        BucketSummary { name: "media".into(),   object_count: 500_000, size_bytes: 21_474_836_480, created_at: Utc::now(), versioning: true  },
        BucketSummary { name: "backups".into(), object_count: 300_000, size_bytes: 10_737_418_240, created_at: Utc::now(), versioning: false },
        BucketSummary { name: "logs".into(),    object_count: 400_000, size_bytes:  8_589_934_592, created_at: Utc::now(), versioning: false },
        BucketSummary { name: "uploads".into(), object_count:  34_567, size_bytes:  2_147_483_648, created_at: Utc::now(), versioning: true  },
    ]
}
fn stub_audit(limit: usize) -> Vec<AuditEntry> {
    (0..limit).map(|i| AuditEntry {
        id: uuid::Uuid::new_v4().to_string(), timestamp: Utc::now(),
        principal: format!("user-{}", i % 5),
        action: ["GET","PUT","DELETE"][i % 3].into(),
        bucket: "media".into(), key: Some(format!("object/{i:06}.bin")),
        status: 200, bytes: Some((i as u64 + 1) * 1024),
        ip: format!("192.168.1.{}", (i % 254) + 1),
    }).collect()
}
