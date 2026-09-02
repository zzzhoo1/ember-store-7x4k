//! Cross-region replication engine.
//! On every PUT/DELETE to a source bucket, matches replication rules
//! and fans out to target regions asynchronously via the queue.

use anyhow::Result;
use bytes::Bytes;
use std::sync::Arc;
use tokio::time::{interval, Duration};
use tracing::info;
use crate::{
    config::{ReplicationRule, ReplicationTarget},
    queue::{ReplicationOp, ReplicationQueue},
};

pub struct ReplicationEngine {
    rules: Vec<ReplicationRule>,
    queue: Arc<ReplicationQueue>,
    http:  reqwest::Client,
}

impl ReplicationEngine {
    pub fn new(rules: Vec<ReplicationRule>) -> Arc<Self> {
        Arc::new(Self {
            rules,
            queue: Arc::new(ReplicationQueue::new()),
            http:  reqwest::Client::new(),
        })
    }

    /// Called after a successful PUT to source bucket
    pub fn on_put(&self, bucket: &str, key: &str, etag: &str, size: u64) {
        for rule in self.matching_rules(bucket, key) {
            for target in &rule.targets {
                self.queue.enqueue(
                    ReplicationOp::Put { key: key.to_string(), etag: etag.to_string(), size },
                    target.clone(),
                );
            }
        }
    }

    /// Called after a successful DELETE
    pub fn on_delete(&self, bucket: &str, key: &str) {
        for rule in self.matching_rules(bucket, key) {
            for target in &rule.targets {
                self.queue.enqueue(
                    ReplicationOp::Delete { key: key.to_string() },
                    target.clone(),
                );
            }
        }
    }

    fn matching_rules<'a>(&'a self, bucket: &str, key: &str) -> Vec<&'a ReplicationRule> {
        self.rules.iter().filter(|r| {
            r.enabled &&
            r.source_bucket == bucket &&
            r.prefix_filter.as_deref().map(|p| key.starts_with(p)).unwrap_or(true)
        }).collect()
    }

    /// Background loop: drain queue every 5 seconds
    pub fn start_worker(self: Arc<Self>) {
        let engine = self.clone();
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                engine.queue.drain_ready(|op, target| {
                    let http = engine.http.clone();
                    async move { Self::replicate_one(&http, op, &target).await }
                }).await;
            }
        });
    }

    async fn replicate_one(http: &reqwest::Client, op: ReplicationOp, target: &ReplicationTarget) -> Result<()> {
        match op {
            ReplicationOp::Put { key, .. } => {
                let url = format!("{}/{}/{}", target.endpoint, target.dest_bucket, key);
                info!(url, "replicating PUT");
                // In full impl: stream object data; stub sends empty body
                http.put(&url)
                    .header("x-amz-storage-class", format!("{:?}", target.storage_class))
                    .basic_auth(&target.access_key, Some(&target.secret_key))
                    .send().await?;
            }
            ReplicationOp::Delete { key } => {
                let url = format!("{}/{}/{}", target.endpoint, target.dest_bucket, key);
                info!(url, "replicating DELETE");
                http.delete(&url)
                    .basic_auth(&target.access_key, Some(&target.secret_key))
                    .send().await?;
            }
        }
        Ok(())
    }
}
