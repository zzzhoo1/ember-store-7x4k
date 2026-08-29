use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketMeta {
    pub name:        String,
    pub created_at:  DateTime<Utc>,
    pub versioning:  bool,
    pub object_count: u64,
    pub size_bytes:  u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectMeta {
    pub bucket:       String,
    pub key:          String,
    pub size:         u64,
    pub etag:         String,
    pub content_type: String,
    pub last_modified: DateTime<Utc>,
    pub version_id:   Option<String>,
    pub is_delete_marker: bool,
    pub tags:         std::collections::HashMap<String, String>,
}
