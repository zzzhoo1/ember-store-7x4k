use axum::{http::StatusCode, Json};
use serde_json::{json, Value};

pub async fn liveness() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

pub async fn readiness() -> (StatusCode, Json<Value>) {
    // TODO: check redb/metadata store
    (StatusCode::OK, Json(json!({ "status": "ready" })))
}
