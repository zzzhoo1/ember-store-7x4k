use axum::extract::ws::{Message, WebSocket};
use std::sync::Arc;
use tokio::time::{interval, Duration};
use crate::metrics::MetricsStore;
use tracing::warn;

pub async fn live_ws(mut socket: WebSocket, metrics: Arc<MetricsStore>) {
    let mut ticker = interval(Duration::from_secs(1));
    loop {
        ticker.tick().await;
        let Some(sample) = metrics.latest() else { continue; };
        let Ok(json) = serde_json::to_string(&sample) else { continue; };
        if socket.send(Message::Text(json)).await.is_err() {
            warn!("dashboard WS client disconnected");
            break;
        }
    }
}
