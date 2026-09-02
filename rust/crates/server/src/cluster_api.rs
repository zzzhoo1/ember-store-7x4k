//! Raft HTTP API — mounted at /raft/*
//! These endpoints are internal cluster communication only.

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json, Router,
    routing::post,
};
use vaults3_cluster::raft::{AppendEntries, VoteRequest};
use vaults3_cluster::RaftNode;

#[derive(Clone)]
pub struct ClusterState {
    pub raft: RaftNode,
}

pub fn router(state: ClusterState) -> Router {
    Router::new()
        .route("/raft/vote",   post(handle_vote))
        .route("/raft/append", post(handle_append))
        .route("/raft/status", axum::routing::get(handle_status))
        .with_state(state)
}

async fn handle_vote(
    State(s): State<ClusterState>,
    Json(req): Json<VoteRequest>,
) -> impl IntoResponse {
    Json(s.raft.handle_vote_request(&req))
}

async fn handle_append(
    State(s): State<ClusterState>,
    Json(req): Json<AppendEntries>,
) -> impl IntoResponse {
    Json(s.raft.handle_append_entries(&req))
}

async fn handle_status(
    State(s): State<ClusterState>,
) -> impl IntoResponse {
    let st = s.raft.state.lock().unwrap();
    Json(serde_json::json!({
        "id":           st.id,
        "role":         format!("{:?}", st.role),
        "term":         st.current_term,
        "leader":       st.leader_id,
        "commit_index": st.commit_index,
        "log_len":      st.log.len(),
    }))
}
