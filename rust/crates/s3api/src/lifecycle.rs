use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use bytes::Bytes;
use crate::error::S3Error;
use crate::object::S3State;
use vaults3_metadata::types::LifecycleRule;
use uuid::Uuid;

/// PUT /{bucket}?lifecycle
pub async fn put_lifecycle(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
    body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    // Minimal XML parse: look for <Days> values
    let xml = String::from_utf8_lossy(&body);
    let expiration_days = parse_xml_u32(&xml, "Expiration", "Days");
    let abort_days      = parse_xml_u32(&xml, "AbortIncompleteMultipartUpload", "DaysAfterInitiation");
    let rule = LifecycleRule {
        id:                    Uuid::new_v4().to_string(),
        prefix:                extract_tag(&xml, "Prefix").unwrap_or_default(),
        expiration_days,
        abort_incomplete_days: abort_days,
        noncurrent_expiry_days: None,
        enabled:               !xml.contains("Disabled"),
    };
    state.metadata.put_lifecycle(&bucket, &[rule])?;
    Ok(StatusCode::OK)
}

/// GET /{bucket}?lifecycle
pub async fn get_lifecycle(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    let rules = state.metadata.get_lifecycle(&bucket)?;
    let items: String = rules.iter().map(|r| {
        let exp = r.expiration_days.map(|d|
            format!("<Expiration><Days>{d}</Days></Expiration>")
        ).unwrap_or_default();
        let abort = r.abort_incomplete_days.map(|d|
            format!("<AbortIncompleteMultipartUpload><DaysAfterInitiation>{d}</DaysAfterInitiation></AbortIncompleteMultipartUpload>")
        ).unwrap_or_default();
        let status = if r.enabled { "Enabled" } else { "Disabled" };
        format!("<Rule><ID>{}</ID><Prefix>{}</Prefix><Status>{status}</Status>{exp}{abort}</Rule>",
            r.id, r.prefix)
    }).collect();
    let xml = format!(r#"<?xml version="1.0"?><LifecycleConfiguration>{items}</LifecycleConfiguration>"#);
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}

/// DELETE /{bucket}?lifecycle
pub async fn delete_lifecycle(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.delete_lifecycle(&bucket)?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Lifecycle worker (background task) ───────────────────────────────────────

use std::sync::Arc;
use vaults3_metadata::MetadataStore;
use vaults3_storage::StorageEngine;

pub async fn run_lifecycle_worker(
    metadata: Arc<MetadataStore>,
    storage:  Arc<StorageEngine>,
    interval_secs: u64,
) {
    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(interval_secs)).await;
        if let Err(e) = tick_lifecycle(&metadata, &storage).await {
            tracing::error!("lifecycle worker error: {e}");
        }
    }
}

async fn tick_lifecycle(metadata: &MetadataStore, storage: &StorageEngine) -> anyhow::Result<()> {
    let buckets = metadata.list_buckets()?;
    for bucket in buckets {
        let rules = metadata.get_lifecycle(&bucket.name)?;
        for rule in rules {
            if !rule.enabled { continue; }
            if let Some(exp_days) = rule.expiration_days {
                let cutoff = chrono::Utc::now() - chrono::Duration::days(exp_days as i64);
                let objects = metadata.list_objects(&bucket.name, &rule.prefix, usize::MAX)?;
                for obj in objects {
                    if obj.last_modified < cutoff {
                        metadata.delete_object(&bucket.name, &obj.key)?;
                        let _ = storage.delete(&bucket.name, &obj.key).await;
                        tracing::info!(bucket = bucket.name, key = obj.key, "lifecycle: expired object deleted");
                    }
                }
            }
        }
    }
    Ok(())
}

// ── tiny XML helpers ──────────────────────────────────────────────────────────

fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let open  = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end   = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

fn parse_xml_u32(xml: &str, _parent: &str, tag: &str) -> Option<u32> {
    extract_tag(xml, tag)?.parse().ok()
}
