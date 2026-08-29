//! Object replication engine
//! When replication-factor=3: primary node writes locally, then fires
//! async PUT to the other 2 replica nodes returned by the hash ring.

use std::sync::Arc;
use crate::ring::ConsistentHashRing;
use crate::peer::PeerClient;
use tracing::{info, warn};

#[derive(Clone)]
pub struct ReplicationEngine {
    ring:       Arc<tokio::sync::RwLock<ConsistentHashRing>>,
    self_id:    String,
    repl_factor: usize,
}

impl ReplicationEngine {
    pub fn new(self_id: String, repl_factor: usize, vnodes: usize) -> Self {
        Self {
            ring:        Arc::new(tokio::sync::RwLock::new(ConsistentHashRing::new(vnodes))),
            self_id,
            repl_factor,
        }
    }

    pub async fn add_node(&self, node: crate::ring::Node) {
        self.ring.write().await.add_node(node);
    }

    pub async fn remove_node(&self, node_id: &str) {
        self.ring.write().await.remove_node(node_id);
    }

    /// Returns true if THIS node is responsible for the given object key
    pub async fn is_primary(&self, bucket: &str, key: &str) -> bool {
        let ring_key = format!("{bucket}/{key}");
        let ring = self.ring.read().await;
        ring.get_node(&ring_key)
            .map(|n| n.id == self.self_id)
            .unwrap_or(true)
    }

    /// Replicate object data to replica nodes (async, best-effort)
    pub async fn replicate(
        &self,
        bucket:       &str,
        key:          &str,
        data:         bytes::Bytes,
        content_type: &str,
    ) {
        let ring_key = format!("{bucket}/{key}");
        let ring  = self.ring.read().await;
        let nodes = ring.get_nodes(&ring_key, self.repl_factor);

        for node in nodes {
            if node.id == self.self_id { continue; }
            let client = PeerClient::new(&node.addr);
            let b = bucket.to_string();
            let k = key.to_string();
            let d = data.clone();
            let ct = content_type.to_string();
            tokio::spawn(async move {
                match client.replicate_object(&b, &k, d, &ct).await {
                    Ok(())  => info!(node = node.id, bucket = b, key = k, "Replicated ok"),
                    Err(e)  => warn!(node = node.id, bucket = b, key = k, "Replication failed: {e}"),
                }
            });
        }
    }

    pub async fn replicate_delete(&self, bucket: &str, key: &str) {
        let ring_key = format!("{bucket}/{key}");
        let ring  = self.ring.read().await;
        let nodes = ring.get_nodes(&ring_key, self.repl_factor);
        for node in nodes {
            if node.id == self.self_id { continue; }
            let client = PeerClient::new(&node.addr);
            let b = bucket.to_string();
            let k = key.to_string();
            tokio::spawn(async move {
                if let Err(e) = client.delete_object(&b, &k).await {
                    warn!(node = node.id, "Delete replication failed: {e}");
                }
            });
        }
    }

    pub async fn node_count(&self) -> usize {
        self.ring.read().await.len()
    }
}
