use axum::{http::StatusCode, Json};
use serde_json::{json, Value};
use std::time::Instant;
use std::sync::OnceLock;

static START: OnceLock<Instant> = OnceLock::new();

pub fn init_start_time() {
    START.get_or_init(Instant::now);
}

fn uptime() -> String {
    let secs = START.get().map(|s| s.elapsed().as_secs()).unwrap_or(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 { format!("{h}h{m}m{s}s") } else { format!("{m}m{s}s") }
}

pub async fn liveness() -> Json<Value> {
    Json(json!({ "status": "ok", "uptime": uptime() }))
}

pub async fn readiness() -> (StatusCode, Json<Value>) {
    // TODO: add redb health probe
    (StatusCode::OK, Json(json!({ "status": "ready" })))
}
