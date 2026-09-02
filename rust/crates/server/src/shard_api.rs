//! Internal shard HTTP API — used by ErasureEngine peers
//! PUT  /internal/shards/{object_id}/{index}  — store a shard
//! GET  /internal/shards/{object_id}/{index}  — retrieve a shard
//! DELETE /internal/shards/{object_id}/{index} — drop a shard

use axum::{
    body::Body,
    extract::Path,
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, put},
    Router,
};
use bytes::Bytes;
use std::sync::Arc;
use vaults3_storage::StorageEngine;
use vaults3_erasure::engine::shard_path;

#[derive(Clone)]
pub struct ShardState {
    pub storage: Arc<StorageEngine>,
}

pub fn router(state: ShardState) -> Router {
    Router::new()
        .route("/internal/shards/:oid/:idx", put(put_shard))
        .route("/internal/shards/:oid/:idx", get(get_shard))
        .route("/internal/shards/:oid/:idx", delete(del_shard))
        .with_state(state)
}

async fn put_shard(
    axum::extract::State(s): axum::extract::State<ShardState>,
    Path((oid, idx)): Path<(String, usize)>,
    body: Bytes,
) -> impl IntoResponse {
    let path = shard_path(&oid, idx);
    match s.storage.put("__shards", &path, body).await {
        Ok(())  => StatusCode::OK,
        Err(_)  => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn get_shard(
    axum::extract::State(s): axum::extract::State<ShardState>,
    Path((oid, idx)): Path<(String, usize)>,
) -> impl IntoResponse {
    let path = shard_path(&oid, idx);
    match s.storage.get("__shards", &path).await {
        Ok(data) => (StatusCode::OK, Body::from(data)).into_response(),
        Err(_)   => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn del_shard(
    axum::extract::State(s): axum::extract::State<ShardState>,
    Path((oid, idx)): Path<(String, usize)>,
) -> impl IntoResponse {
    let path = shard_path(&oid, idx);
    let _ = s.storage.delete("__shards", &path).await;
    StatusCode::NO_CONTENT
}
