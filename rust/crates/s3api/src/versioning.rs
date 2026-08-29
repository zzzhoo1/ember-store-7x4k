use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use std::collections::HashMap;
use crate::error::S3Error;
use crate::object::S3State;
use vaults3_metadata::types::BucketMeta;
use chrono::Utc;
use uuid::Uuid;

/// PUT /{bucket}?versioning
pub async fn put_versioning(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
    body: bytes::Bytes,
) -> Result<impl IntoResponse, S3Error> {
    let mut meta = state.metadata.get_bucket(&bucket)?
        .ok_or(S3Error::NoSuchBucket)?;
    // Parse <VersioningConfiguration><Status>Enabled</Status></VersioningConfiguration>
    let body_str = String::from_utf8_lossy(&body);
    meta.versioning = body_str.contains("Enabled");
    state.metadata.put_bucket(&meta)?;
    Ok(StatusCode::OK)
}

/// GET /{bucket}?versioning
pub async fn get_versioning(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    let meta = state.metadata.get_bucket(&bucket)?
        .ok_or(S3Error::NoSuchBucket)?;
    let status = if meta.versioning { "Enabled" } else { "Suspended" };
    let xml = format!(
        r#"<?xml version="1.0"?><VersioningConfiguration><Status>{status}</Status></VersioningConfiguration>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}

/// GET /{bucket}?versions
pub async fn list_versions(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    let prefix = params.get("prefix").cloned().unwrap_or_default();
    let objects = state.metadata.list_objects(&bucket, &prefix, 1000)?;
    let mut items = String::new();
    for obj in objects {
        let versions = state.metadata.list_versions(&bucket, &obj.key)?;
        for v in versions {
            if v.is_delete_marker {
                items.push_str(&format!(
                    "<DeleteMarker><Key>{}</Key><VersionId>{}</VersionId><LastModified>{}</LastModified></DeleteMarker>",
                    v.key, v.version_id, v.last_modified.to_rfc3339()
                ));
            } else {
                items.push_str(&format!(
                    "<Version><Key>{}</Key><VersionId>{}</VersionId><Size>{}</Size><ETag>\"{}\"</ETag><LastModified>{}</LastModified></Version>",
                    v.key, v.version_id, v.size, v.etag, v.last_modified.to_rfc3339()
                ));
            }
        }
    }
    let xml = format!(
        r#"<?xml version="1.0"?><ListVersionsResult><Name>{bucket}</Name>{items}</ListVersionsResult>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}
