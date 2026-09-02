use anyhow::Result;
use axum::{
    Router,
    middleware,
    routing::{delete, get, head, post, put},
};
use std::sync::Arc;
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};
use crate::config::Config;
use crate::middleware as mw;
use vaults3_s3api::object::S3State;
use vaults3_storage::StorageEngine;
use vaults3_metadata::MetadataStore;
use vaults3_auth::ratelimit::RateLimiter;

pub async fn build(cfg: Config) -> Result<Router> {
    let storage   = Arc::new(StorageEngine::new(&cfg.storage.data_dir));
    let metadata  = Arc::new(MetadataStore::open(&cfg.storage.metadata_dir)?);
    let ratelimit = Arc::new(RateLimiter::new(100, 20.0)); // 100 burst, 20 req/s

    tokio::spawn(vaults3_s3api::lifecycle::run_lifecycle_worker(
        Arc::clone(&metadata), Arc::clone(&storage), 3600,
    ));

    // Prune rate-limiter stale entries every 5 min
    { let rl = Arc::clone(&ratelimit);
      tokio::spawn(async move { loop {
          tokio::time::sleep(tokio::time::Duration::from_secs(300)).await;
          rl.prune(600.0);
      }});
    }

    let state = S3State {
        storage:          Arc::clone(&storage),
        metadata:         Arc::clone(&metadata),
        admin_access_key: cfg.auth.admin_access_key.clone(),
        admin_secret_key: cfg.auth.admin_secret_key.clone(),
        ratelimit:        Arc::clone(&ratelimit),
    };

    let app = Router::new()
        // Health / Metrics
        .route("/health",  get(crate::health::liveness))
        .route("/ready",   get(crate::health::readiness))
        .route("/metrics", get(metrics_handler))
        // S3 bucket level
        .route("/",          get(vaults3_s3api::bucket::list_buckets))
        .route("/:bucket",   put(vaults3_s3api::bucket::create_bucket))
        .route("/:bucket",   delete(vaults3_s3api::bucket::delete_bucket))
        .route("/:bucket",   head(vaults3_s3api::bucket::head_bucket))
        .route("/:bucket",   get(vaults3_s3api::object::list_objects_v2))
        // S3 object level
        .route("/:bucket/:key", put(vaults3_s3api::object::put_object))
        .route("/:bucket/:key", get(vaults3_s3api::object::get_object))
        .route("/:bucket/:key", delete(vaults3_s3api::object::delete_object))
        .route("/:bucket/:key", head(vaults3_s3api::object::head_object))
        .route("/:bucket/:key", post(vaults3_s3api::multipart::initiate_or_complete))
        // IAM API
        .route("/api/v1/iam/users",                     get(vaults3_s3api::iam_api::list_users))
        .route("/api/v1/iam/users/:name",               post(vaults3_s3api::iam_api::create_user))
        .route("/api/v1/iam/users/:name",               delete(vaults3_s3api::iam_api::delete_user))
        .route("/api/v1/iam/users/:name/attach-policy", post(vaults3_s3api::iam_api::attach_policy))
        .route("/api/v1/iam/policies",                  get(vaults3_s3api::iam_api::list_policies))
        .route("/api/v1/iam/policies",                  post(vaults3_s3api::iam_api::create_policy))
        .route("/api/v1/iam/policies/:name",            delete(vaults3_s3api::iam_api::delete_policy))
        // Presign API
        .route("/api/v1/presign", post(presign_handler))
        .with_state(state)
        .layer(middleware::from_fn(mw::rate_limit))
        .layer(middleware::from_fn(mw::sigv4_auth))
        .layer(middleware::from_fn(mw::security_headers))
        .layer(middleware::from_fn(mw::request_id))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new());

    Ok(app)
}

async fn metrics_handler() -> String {
    let mut buf = Vec::new();
    prometheus::TextEncoder::new().encode(&prometheus::gather(), &mut buf).unwrap_or_default();
    String::from_utf8(buf).unwrap_or_default()
}

use axum::{extract::State, Json};
use serde::Deserialize;

#[derive(Deserialize)]
struct PresignReq {
    bucket:      String,
    key:         String,
    method:      Option<String>,
    expires:     Option<u64>,
    endpoint:    Option<String>,
}

async fn presign_handler(
    State(state): State<S3State>,
    Json(req): Json<PresignReq>,
) -> axum::response::Response {
    use vaults3_s3api::presign::{generate, PresignInput};
    let url = generate(&PresignInput {
        access_key:   &state.admin_access_key,
        secret_key:   &state.admin_secret_key,
        region:       "us-east-1",
        bucket:       &req.bucket,
        key:          &req.key,
        method:       req.method.as_deref().unwrap_or("GET"),
        expires_secs: req.expires.unwrap_or(3600),
        endpoint:     req.endpoint.as_deref().unwrap_or("http://localhost:9000"),
    });
    axum::Json(serde_json::json!({ "url": url })).into_response()
}
