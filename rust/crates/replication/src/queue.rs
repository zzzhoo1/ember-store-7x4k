//! In-memory replication event queue with retry backoff.

use crate::config::ReplicationTarget;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReplicationOp {
    Put { key: String, etag: String, size: u64 },
    Delete { key: String },
}

#[derive(Debug)]
struct QueueItem {
    op:       ReplicationOp,
    target:   ReplicationTarget,
    attempts: u32,
    next_try: DateTime<Utc>,
}

pub struct ReplicationQueue {
    inner: Mutex<VecDeque<QueueItem>>,
}

impl ReplicationQueue {
    pub fn new() -> Self { Self { inner: Mutex::new(VecDeque::new()) } }

    pub fn enqueue(&self, op: ReplicationOp, target: ReplicationTarget) {
        self.inner.lock().unwrap().push_back(QueueItem {
            op, target, attempts: 0, next_try: Utc::now(),
        });
    }

    /// Drain items that are ready to retry, apply `f`, re-enqueue failures.
    pub async fn drain_ready<F, Fut>(&self, f: F)
    where
        F: Fn(ReplicationOp, ReplicationTarget) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let ready: Vec<QueueItem> = {
            let mut q = self.inner.lock().unwrap();
            let now = Utc::now();
            let mut ready = Vec::new();
            let mut remaining = VecDeque::new();
            while let Some(item) = q.pop_front() {
                if item.next_try <= now { ready.push(item); }
                else { remaining.push_back(item); }
            }
            *q = remaining;
            ready
        };

        for mut item in ready {
            match f(item.op.clone(), item.target.clone()).await {
                Ok(()) => info!("replication ok: {:?}", item.op),
                Err(e) => {
                    item.attempts += 1;
                    if item.attempts >= 10 {
                        warn!("replication failed after 10 attempts, dropping: {e}");
                    } else {
                        // Exponential backoff: 2^attempts seconds, max 5 min
                        let delay = Duration::from_secs(2u64.pow(item.attempts).min(300));
                        item.next_try = Utc::now() + chrono::Duration::from_std(delay).unwrap();
                        self.inner.lock().unwrap().push_back(item);
                    }
                }
            }
        }
    }
}
