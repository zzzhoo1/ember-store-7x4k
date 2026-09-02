use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use bytes::Bytes;
use std::collections::HashMap;
use crate::error::S3Error;
use crate::object::S3State;
use vaults3_metadata::types::MultipartPart;
use chrono::Utc;
use uuid::Uuid;

/// POST /{bucket}/{key}?uploads  → CreateMultipartUpload
/// POST /{bucket}/{key}?uploadId=X → CompleteMultipartUpload
pub async fn initiate_or_complete(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    if params.contains_key("uploads") {
        return create_multipart(state, bucket, key, headers).await;
    }
    if let Some(upload_id) = params.get("uploadId") {
        return complete_multipart(state, bucket, key, upload_id.clone(), body).await;
    }
    Err(S3Error::InvalidRequest("missing ?uploads or ?uploadId".into()))
}

/// PUT /{bucket}/{key}?partNumber=N&uploadId=X
pub async fn upload_part(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
    body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    let upload_id = params.get("uploadId")
        .ok_or_else(|| S3Error::InvalidRequest("missing uploadId".into()))?.clone();
    let part_number: u32 = params.get("partNumber")
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| S3Error::InvalidRequest("invalid partNumber".into()))?;

    let part_key = format!(".multipart/{upload_id}/{part_number:05}");
    let etag = format!("{:x}", simple_hash(&body));
    state.storage.put(&bucket, &part_key, body.clone()).await
        .map_err(S3Error::Internal)?;

    let part = MultipartPart { part_number, etag: etag.clone(), size: body.len() as u64 };
    state.metadata.put_multipart_part(&upload_id, part)?;

    tracing::info!(bucket, key, part_number, "UploadPart ok");
    Ok((
        StatusCode::OK,
        [("etag", format!("\"{etag}\""))],
    ))
}

/// DELETE /{bucket}/{key}?uploadId=X
pub async fn abort_multipart(
    State(state): State<S3State>,
    Path((bucket, key)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, S3Error> {
    let upload_id = params.get("uploadId")
        .ok_or_else(|| S3Error::InvalidRequest("missing uploadId".into()))?.clone();
    state.metadata.delete_multipart(&upload_id)?;
    // Clean up part files
    let prefix = format!(".multipart/{upload_id}/");
    let _ = state.storage.delete_prefix(&bucket, &prefix).await;
    tracing::info!(bucket, key, upload_id, "AbortMultipartUpload ok");
    Ok(StatusCode::NO_CONTENT)
}

/// GET /{bucket}?uploads  → ListMultipartUploads
pub async fn list_multipart_uploads(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    let uploads = state.metadata.list_multipart_uploads(&bucket)?;
    let items: String = uploads.iter().map(|u| {
        format!("<Upload><Key>{}</Key><UploadId>{}</UploadId></Upload>", u.key, u.upload_id)
    }).collect();
    let xml = format!(
        r#"<?xml version="1.0"?><ListMultipartUploadsResult><Bucket>{bucket}</Bucket>{items}</ListMultipartUploadsResult>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}

// ── internal ─────────────────────────────────────────────────────────────────

async fn create_multipart(
    state: S3State,
    bucket: String,
    key: String,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    let upload_id = Uuid::new_v4().to_string();
    let content_type = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    state.metadata.create_multipart_upload(&upload_id, &bucket, &key, &content_type)?;
    let xml = format!(
        r#"<?xml version="1.0"?><InitiateMultipartUploadResult><Bucket>{bucket}</Bucket><Key>{key}</Key><UploadId>{upload_id}</UploadId></InitiateMultipartUploadResult>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml).into_response())
}

async fn complete_multipart(
    state: S3State,
    bucket: String,
    key: String,
    upload_id: String,
    _body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    let upload = state.metadata.get_multipart_upload(&upload_id)?
        .ok_or_else(|| S3Error::InvalidRequest("no such uploadId".into()))?;

    let mut parts = state.metadata.list_multipart_parts(&upload_id)?;
    parts.sort_by_key(|p| p.part_number);

    // Concatenate parts
    let mut combined = bytes::BytesMut::new();
    for part in &parts {
        let part_key = format!(".multipart/{upload_id}/{:05}", part.part_number);
        let data = state.storage.get(&bucket, &part_key).await
            .map_err(S3Error::Internal)?;
        combined.extend_from_slice(&data);
        let _ = state.storage.delete(&bucket, &part_key).await;
    }

    let final_data = combined.freeze();
    let etag = format!("{:x}-{}", simple_hash(&final_data), parts.len());
    state.storage.put(&bucket, &key, final_data.clone()).await
        .map_err(S3Error::Internal)?;

    let meta = vaults3_metadata::types::ObjectMeta {
        bucket: bucket.clone(),
        key:    key.clone(),
        size:   final_data.len() as u64,
        etag:   etag.clone(),
        content_type: upload.content_type,
        last_modified: Utc::now(),
        version_id:    Some(Uuid::new_v4().to_string()),
        is_delete_marker: false,
        tags: HashMap::new(),
    };
    state.metadata.put_object(&meta)?;
    state.metadata.delete_multipart(&upload_id)?;

    let xml = format!(
        r#"<?xml version="1.0"?><CompleteMultipartUploadResult><Bucket>{bucket}</Bucket><Key>{key}</Key><ETag>"{etag}"</ETag></CompleteMultipartUploadResult>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml).into_response())
}

fn simple_hash(data: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    use std::collections::hash_map::DefaultHasher;
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    h.finish()
}
