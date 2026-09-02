//! HTTP peer client — sends Raft RPCs and replication requests to other nodes

use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use crate::raft::{AppendEntries, AppendResponse, VoteRequest, VoteResponse};

#[derive(Clone)]
pub struct PeerClient {
    http:    Client,
    base_url: String,
}

impl PeerClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            http:     Client::builder()
                .timeout(std::time::Duration::from_secs(3))
                .build().unwrap(),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    pub async fn request_vote(&self, req: &VoteRequest) -> Result<VoteResponse> {
        Ok(self.http
            .post(format!("{}/raft/vote", self.base_url))
            .json(req)
            .send().await?
            .json().await?)
    }

    pub async fn append_entries(&self, req: &AppendEntries) -> Result<AppendResponse> {
        Ok(self.http
            .post(format!("{}/raft/append", self.base_url))
            .json(req)
            .send().await?
            .json().await?)
    }

    pub async fn replicate_object(
        &self, bucket: &str, key: &str, data: bytes::Bytes, content_type: &str,
    ) -> Result<()> {
        let resp = self.http
            .put(format!("{}/{bucket}/{key}", self.base_url))
            .header("x-internal-replication", "true")
            .header("content-type", content_type)
            .body(data)
            .send().await?;
        if resp.status().is_success() { Ok(()) }
        else { anyhow::bail!("replication failed: {}", resp.status()) }
    }

    pub async fn delete_object(&self, bucket: &str, key: &str) -> Result<()> {
        self.http
            .delete(format!("{}/{bucket}/{key}", self.base_url))
            .header("x-internal-replication", "true")
            .send().await?;
        Ok(())
    }
}
