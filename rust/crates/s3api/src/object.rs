use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use std::collections::HashMap;
use crate::error::S3Error;
use crate::xml;
use vaults3_storage::StorageEngine;
use vaults3_metadata::{MetadataStore, types::{ObjectMeta}};
use chrono::Utc;
use uuid::Uuid;

#[derive(Clone)]
pub struct S3State {
    pub storage:  std::sync::Arc<StorageEngine>,
    pub metadata: std::sync::Arc<MetadataStore>,
    pub admin_access_key: String,
    pub admin_secret_key: String,
}

pub async fn put_object(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    // Ensure bucket exists
    state.metadata.get_bucket(&bucket)?
        .ok_or(S3Error::NoSuchBucket)?;

    let content_type = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();

    let size = body.len() as u64;
    let etag = format!("{:x}", md5_bytes(&body));

    state.storage.put(&bucket, &key, body).await?;

    let meta = ObjectMeta {
        bucket: bucket.clone(),
        key: key.clone(),
        size,
        etag: etag.clone(),
        content_type,
        last_modified: Utc::now(),
        version_id: Some(Uuid::new_v4().to_string()),
        is_delete_marker: false,
        tags: HashMap::new(),
    };
    state.metadata.put_object(&meta)?;

    tracing::info!(bucket, key, size, "PutObject ok");
    Ok((
        StatusCode::OK,
        [("etag", format!("\"{etag}\""))],
    ))
}

pub async fn get_object(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, S3Error> {
    let meta = state.metadata.get_object(&bucket, &key)?
        .ok_or(S3Error::NoSuchKey)?;

    let data = state.storage.get(&bucket, &key).await
        .map_err(|e| S3Error::Internal(e))?;

    // Range request support
    if let Some(range_hdr) = headers.get("range") {
        if let Some(slice) = parse_range(range_hdr.to_str().unwrap_or(""), data.len()) {
            let (start, end) = slice;
            let chunk = data.slice(start..end);
            return Ok((
                StatusCode::PARTIAL_CONTENT,
                [
                    ("content-type",   meta.content_type.clone()),
                    ("content-length", chunk.len().to_string()),
                    ("content-range",  format!("bytes {start}-{}-{}", end-1, data.len())),
                    ("etag",           format!("\"{}\"", meta.etag)),
                    ("last-modified",  meta.last_modified.to_rfc2822()),
                ],
                Body::from(chunk),
            ).into_response());
        }
    }

    tracing::info!(bucket, key, "GetObject ok");
    Ok((
        StatusCode::OK,
        [
            ("content-type",   meta.content_type),
            ("content-length", data.len().to_string()),
            ("etag",           format!("\"{}\"", meta.etag)),
            ("last-modified",  meta.last_modified.to_rfc2822()),
        ],
        Body::from(data),
    ).into_response())
}

pub async fn head_object(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
) -> Result<impl IntoResponse, S3Error> {
    let meta = state.metadata.get_object(&bucket, &key)?
        .ok_or(S3Error::NoSuchKey)?;
    Ok((
        StatusCode::OK,
        [
            ("content-type",   meta.content_type),
            ("content-length", meta.size.to_string()),
            ("etag",           format!("\"{}\"", meta.etag)),
            ("last-modified",  meta.last_modified.to_rfc2822()),
        ],
    ))
}

pub async fn delete_object(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.delete_object(&bucket, &key)?;
    let _ = state.storage.delete(&bucket, &key).await;
    tracing::info!(bucket, key, "DeleteObject ok");
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_objects_v2(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;

    let prefix    = params.get("prefix").cloned().unwrap_or_default();
    let max_keys: usize = params.get("max-keys")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);

    let objects = state.metadata.list_objects(&bucket, &prefix, max_keys)?;
    let contents: String = objects.iter().map(|o| {
        format!(
            "<Contents><Key>{}</Key><Size>{}</Size><ETag>\"{}\"</ETag><LastModified>{}</LastModified></Contents>",
            o.key, o.size, o.etag, o.last_modified.to_rfc3339()
        )
    }).collect();

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult><Name>{bucket}</Name><Prefix>{prefix}</Prefix><KeyCount>{}</KeyCount><MaxKeys>{max_keys}</MaxKeys><IsTruncated>false</IsTruncated>{contents}</ListBucketResult>"#,
        objects.len()
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}

// ── helpers ──────────────────────────────────────────────────────────────────

fn md5_bytes(data: &[u8]) -> u128 {
    // Simple non-crypto checksum for ETag (replace with real md5 crate if needed)
    let mut h: u128 = 0;
    for &b in data { h = h.wrapping_mul(31).wrapping_add(b as u128); }
    h
}

fn parse_range(hdr: &str, len: usize) -> Option<(usize, usize)> {
    // "bytes=start-end"
    let s = hdr.strip_prefix("bytes=")?;
    let mut parts = s.splitn(2, '-');
    let start: usize = parts.next()?.parse().ok()?;
    let end: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(len);
    Some((start, end.min(len)))
}
