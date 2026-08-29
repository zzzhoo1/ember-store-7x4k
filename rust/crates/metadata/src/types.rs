use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketMeta {
    pub name:         String,
    pub created_at:   DateTime<Utc>,
    pub versioning:   bool,
    pub object_count: u64,
    pub size_bytes:   u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectMeta {
    pub bucket:           String,
    pub key:              String,
    pub size:             u64,
    pub etag:             String,
    pub content_type:     String,
    pub last_modified:    DateTime<Utc>,
    pub version_id:       Option<String>,
    pub is_delete_marker: bool,
    pub tags:             HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultipartUpload {
    pub upload_id:    String,
    pub bucket:       String,
    pub key:          String,
    pub content_type: String,
    pub created_at:   DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultipartPart {
    pub part_number: u32,
    pub etag:        String,
    pub size:        u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifecycleRule {
    pub id:                     String,
    pub prefix:                 String,
    pub expiration_days:        Option<u32>,
    pub abort_incomplete_days:  Option<u32>,
    pub noncurrent_expiry_days: Option<u32>,
    pub enabled:                bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionRecord {
    pub bucket:           String,
    pub key:              String,
    pub version_id:       String,
    pub is_delete_marker: bool,
    pub size:             u64,
    pub etag:             String,
    pub last_modified:    DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IamUser {
    pub name:       String,
    pub access_key: String,
    pub secret_key: String,
    pub policies:   Vec<String>,
    pub active:     bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IamPolicy {
    pub name:       String,
    pub document:   String,    // raw JSON policy document
    pub created_at: DateTime<Utc>,
}
