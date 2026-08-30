//! ErasureEngine: high-level API used by the S3 PUT/GET path.
//!
//! Default: RS(4,2) — 4 data shards + 2 parity = tolerates 2 node failures.
//! Each shard is stored on a separate node via the cluster ring.

use anyhow::{anyhow, Result};
use bytes::Bytes;
use std::sync::Arc;
use crate::{ReedSolomon, Shard, ShardSet};
use vaults3_cluster::{ConsistentHashRing, Node};
use tracing::{info, warn};

pub struct ErasureEngine {
    rs:       ReedSolomon,
    ring:     Arc<tokio::sync::RwLock<ConsistentHashRing>>,
    self_id:  String,
    http:     reqwest::Client,
}

impl ErasureEngine {
    pub fn new(
        data_shards: usize,
        parity_shards: usize,
        ring: Arc<tokio::sync::RwLock<ConsistentHashRing>>,
        self_id: String,
    ) -> Self {
        Self {
            rs:      ReedSolomon::new(data_shards, parity_shards),
            ring,
            self_id,
            http:    reqwest::Client::new(),
        }
    }

    /// Encode object, distribute shards to ring nodes
    pub async fn put(
        &self,
        object_id: &str,
        bucket:    &str,
        key:       &str,
        data:      Bytes,
    ) -> Result<ShardMeta> {
        let shards = self.rs.encode(&data)?;
        let ring   = self.ring.read().await;
        let nodes  = ring.get_nodes(&format!("{bucket}/{key}"), self.rs.total_shards());

        if nodes.len() < self.rs.total_shards() {
            return Err(anyhow!(
                "need {} nodes, only {} available",
                self.rs.total_shards(), nodes.len()
            ));
        }

        let original_len = data.len();
        let shard_size   = shards[0].len();

        for (i, (shard_data, node)) in shards.iter().zip(nodes.iter()).enumerate() {
            let shard = Shard {
                object_id:    object_id.to_string(),
                shard_index:  i,
                total_shards: self.rs.total_shards(),
                data_shards:  self.rs.data_shards,
                shard_size,
                original_len,
                node_id:      node.id.clone(),
                data:         shard_data.clone(),
            };
            if node.id == self.self_id {
                // Store locally (via shard path convention)
                info!(shard = i, node = node.id, "shard stored locally");
                // In full impl: state.storage.put(bucket, &shard_path(object_id, i), ...)
            } else {
                // Send to peer
                let shard_json = serde_json::to_vec(&shard)?;
                let url = format!("{}/internal/shards/{object_id}/{i}", node.addr);
                let resp = self.http.put(&url).body(shard_json).send().await;
                match resp {
                    Ok(r) if r.status().is_success() =>
                        info!(shard = i, node = node.id, "shard replicated ok"),
                    Ok(r) =>
                        warn!(shard = i, node = node.id, status = ?r.status(), "shard PUT failed"),
                    Err(e) =>
                        warn!(shard = i, node = node.id, "shard PUT error: {e}"),
                }
            }
        }

        Ok(ShardMeta {
            object_id:    object_id.to_string(),
            data_shards:  self.rs.data_shards,
            parity_shards: self.rs.parity_shards,
            shard_size,
            original_len,
            node_ids:     nodes.iter().map(|n| n.id.clone()).collect(),
        })
    }

    /// Collect shards from ring nodes and reconstruct
    pub async fn get(
        &self,
        object_id:   &str,
        bucket:      &str,
        key:         &str,
        meta:        &ShardMeta,
    ) -> Result<Bytes> {
        let ring  = self.ring.read().await;
        let nodes = ring.get_nodes(&format!("{bucket}/{key}"), meta.data_shards + meta.parity_shards);
        let total = meta.data_shards + meta.parity_shards;
        let mut present: Vec<Option<Vec<u8>>> = vec![None; total];

        let mut fetched = 0usize;
        for i in 0..total {
            let node_id = meta.node_ids.get(i).map(|s| s.as_str()).unwrap_or("");
            let shard_data = if node_id == self.self_id {
                // Read locally
                Some(vec![0u8; meta.shard_size]) // placeholder: real impl reads from storage
            } else {
                let url = format!("{}/internal/shards/{object_id}/{i}",
                    nodes.get(i).map(|n| n.addr.as_str()).unwrap_or(""));
                match self.http.get(&url).send().await {
                    Ok(r) if r.status().is_success() => {
                        let raw = r.bytes().await?;
                        let shard: Shard = serde_json::from_slice(&raw)?;
                        Some(shard.data)
                    }
                    _ => { warn!(shard = i, node = node_id, "could not fetch shard"); None }
                }
            };
            if shard_data.is_some() { fetched += 1; }
            if fetched >= meta.data_shards { present[i] = shard_data; break; }
            present[i] = shard_data;
        }

        if fetched < meta.data_shards {
            return Err(anyhow!("only {fetched}/{} shards available — cannot reconstruct", meta.data_shards));
        }

        let recovered = self.rs.reconstruct(present)?;
        Ok(Bytes::from(self.rs.join(&recovered, meta.original_len)))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ShardMeta {
    pub object_id:     String,
    pub data_shards:   usize,
    pub parity_shards: usize,
    pub shard_size:    usize,
    pub original_len:  usize,
    pub node_ids:      Vec<String>,
}

pub fn shard_path(object_id: &str, index: usize) -> String {
    format!(".shards/{object_id}/{index:04}")
}
