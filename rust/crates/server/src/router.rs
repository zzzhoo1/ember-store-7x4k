use anyhow::Result;
use axum::{
    Router,
    middleware,
    routing::{delete, get, head, post, put},
};
use std::sync::Arc;
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    trace::TraceLayer,
};
use crate::config::Config;
use crate::middleware as mw;
use vaults3_s3api::object::S3State;
use vaults3_storage::StorageEngine;
use vaults3_metadata::MetadataStore;

pub async fn build(cfg: Config) -> Result<Router> {
    let storage  = Arc::new(StorageEngine::new(&cfg.storage.data_dir));
    let metadata = Arc::new(MetadataStore::open(&cfg.storage.metadata_dir)?);

    // Spawn lifecycle background worker
    tokio::spawn(vaults3_s3api::lifecycle::run_lifecycle_worker(
        Arc::clone(&metadata),
        Arc::clone(&storage),
        3600,
    ));

    let state = S3State {
        storage,
        metadata,
        admin_access_key: cfg.auth.admin_access_key.clone(),
        admin_secret_key: cfg.auth.admin_secret_key.clone(),
    };

    let app = Router::new()
        // ── Health / Metrics ─────────────────────────────────────────────────
        .route("/health",  get(crate::health::liveness))
        .route("/ready",   get(crate::health::readiness))
        .route("/metrics", get(metrics_handler))
        // ── Bucket level ─────────────────────────────────────────────────────
        .route("/",        get(vaults3_s3api::bucket::list_buckets))
        .route("/:bucket", put(vaults3_s3api::bucket::create_bucket))
        .route("/:bucket", delete(vaults3_s3api::bucket::delete_bucket))
        .route("/:bucket", head(vaults3_s3api::bucket::head_bucket))
        .route("/:bucket", get(vaults3_s3api::object::list_objects_v2))
        // ── Versioning ───────────────────────────────────────────────────────
        // (query-param routing handled inside handler via Query extractor)
        // ── Object level ─────────────────────────────────────────────────────
        .route("/:bucket/:key", put(vaults3_s3api::object::put_object))
        .route("/:bucket/:key", get(vaults3_s3api::object::get_object))
        .route("/:bucket/:key", delete(vaults3_s3api::object::delete_object))
        .route("/:bucket/:key", head(vaults3_s3api::object::head_object))
        .route("/:bucket/:key", post(vaults3_s3api::multipart::initiate_or_complete))
        // ── Shared state ─────────────────────────────────────────────────────
        .with_state(state)
        // ── Middleware ───────────────────────────────────────────────────────
        .layer(middleware::from_fn(mw::sigv4_auth))
        .layer(middleware::from_fn(mw::security_headers))
        .layer(middleware::from_fn(mw::request_id))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new());

    Ok(app)
}

async fn metrics_handler() -> String {
    use prometheus::{Encoder, TextEncoder};
    let mut buf = Vec::new();
    TextEncoder::new().encode(&prometheus::gather(), &mut buf).unwrap_or_default();
    String::from_utf8(buf).unwrap_or_default()
}
