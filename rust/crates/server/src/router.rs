use anyhow::Result;
use axum::{
    Router,
    routing::{get, put, delete, head, post},
};
use tower_http::{
    trace::TraceLayer,
    cors::CorsLayer,
    compression::CompressionLayer,
};
use crate::config::Config;

pub async fn build(cfg: Config) -> Result<Router> {
    let app = Router::new()
        // Health
        .route("/health", get(crate::health::liveness))
        .route("/ready",  get(crate::health::readiness))
        // Metrics
        .route("/metrics", get(metrics_handler))
        // S3 API — bucket level
        .route("/",              get(vaults3_s3api::bucket::list_buckets))
        .route("/:bucket",       put(vaults3_s3api::bucket::create_bucket))
        .route("/:bucket",       delete(vaults3_s3api::bucket::delete_bucket))
        .route("/:bucket",       head(vaults3_s3api::bucket::head_bucket))
        .route("/:bucket",       get(vaults3_s3api::object::list_objects_v2))
        // S3 API — object level
        .route("/:bucket/:key",  put(vaults3_s3api::object::put_object))
        .route("/:bucket/:key",  get(vaults3_s3api::object::get_object))
        .route("/:bucket/:key",  delete(vaults3_s3api::object::delete_object))
        .route("/:bucket/:key",  head(vaults3_s3api::object::head_object))
        // Multipart
        .route("/:bucket/:key",  post(vaults3_s3api::multipart::initiate_or_complete))
        // Middleware
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new());

    Ok(app)
}

async fn metrics_handler() -> String {
    use prometheus::{Encoder, TextEncoder};
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buf = Vec::new();
    encoder.encode(&metric_families, &mut buf).unwrap_or_default();
    String::from_utf8(buf).unwrap_or_default()
}
