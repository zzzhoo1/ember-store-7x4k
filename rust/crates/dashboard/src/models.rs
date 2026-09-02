use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterStatus {
    pub node_id:      String,
    pub role:         String,
    pub term:         u64,
    pub commit_index: u64,
    pub peers:        Vec<PeerInfo>,
    pub healthy:      bool,
    pub uptime_secs:  u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerInfo {
    pub id:         String,
    pub addr:       String,
    pub healthy:    bool,
    pub latency_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub total_objects: u64,
    pub total_bytes:   u64,
    pub bucket_count:  u64,
    pub shard_count:   u64,
    pub used_pct:      f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThroughputMetrics {
    pub timestamp:      DateTime<Utc>,
    pub reads_per_sec:  f64,
    pub writes_per_sec: f64,
    pub bytes_in:       u64,
    pub bytes_out:      u64,
    pub p50_ms:         f64,
    pub p95_ms:         f64,
    pub p99_ms:         f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketSummary {
    pub name:         String,
    pub object_count: u64,
    pub size_bytes:   u64,
    pub created_at:   DateTime<Utc>,
    pub versioning:   bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id:        String,
    pub timestamp: DateTime<Utc>,
    pub principal: String,
    pub action:    String,
    pub bucket:    String,
    pub key:       Option<String>,
    pub status:    u16,
    pub bytes:     Option<u64>,
    pub ip:        String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardOverview {
    pub cluster:     ClusterStatus,
    pub storage:     StorageStats,
    pub throughput:  ThroughputMetrics,
    pub top_buckets: Vec<BucketSummary>,
}
