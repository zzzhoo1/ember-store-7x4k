//! Raft state machine stub (openraft)
//! TODO: implement AppData, AppDataResponse, NodeId, Storage
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RaftRequest {
    PutBucket { name: String },
    DeleteBucket { name: String },
    PutObjectMeta { bucket: String, key: String },
    DeleteObjectMeta { bucket: String, key: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaftResponse {
    pub ok: bool,
}
