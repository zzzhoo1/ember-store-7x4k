use serde::{Deserialize, Serialize};

/// One cross-region replication rule attached to a source bucket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplicationRule {
    pub id:             String,
    pub source_bucket:  String,
    pub prefix_filter:  Option<String>,  // replicate only keys matching this prefix
    pub targets:        Vec<ReplicationTarget>,
    pub enabled:        bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplicationTarget {
    pub region:        String,
    pub endpoint:      String,   // https://vaults3.us-west-2.example.com
    pub dest_bucket:   String,
    pub access_key:    String,
    pub secret_key:    String,
    pub storage_class: StorageClass,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StorageClass {
    Standard,
    InfrequentAccess,
    Glacier,
    GlacierDeepArchive,
}
