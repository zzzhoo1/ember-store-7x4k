use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use crate::error::S3Error;
use crate::object::S3State;
use vaults3_metadata::types::BucketMeta;
use chrono::Utc;

pub async fn list_buckets(
    State(state): State<S3State>,
) -> Result<impl IntoResponse, S3Error> {
    let buckets = state.metadata.list_buckets()?;
    let items: String = buckets.iter().map(|b| {
        format!("<Bucket><Name>{}</Name><CreationDate>{}</CreationDate></Bucket>",
            b.name, b.created_at.to_rfc3339())
    }).collect();
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListAllMyBucketsResult><Owner><ID>admin</ID><DisplayName>admin</DisplayName></Owner><Buckets>{items}</Buckets></ListAllMyBucketsResult>"#
    );
    Ok((StatusCode::OK, [("content-type", "application/xml")], xml))
}

pub async fn create_bucket(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    validate_bucket_name(&bucket)?;
    if state.metadata.get_bucket(&bucket)?.is_some() {
        return Err(S3Error::BucketAlreadyExists);
    }
    state.metadata.put_bucket(&BucketMeta {
        name:         bucket.clone(),
        created_at:   Utc::now(),
        versioning:   false,
        object_count: 0,
        size_bytes:   0,
    })?;
    tracing::info!(bucket, "CreateBucket ok");
    Ok(StatusCode::OK)
}

pub async fn delete_bucket(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    state.metadata.delete_bucket(&bucket)?;
    tracing::info!(bucket, "DeleteBucket ok");
    Ok(StatusCode::NO_CONTENT)
}

pub async fn head_bucket(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    Ok(StatusCode::OK)
}

fn validate_bucket_name(name: &str) -> Result<(), S3Error> {
    if name.len() < 3 || name.len() > 63 {
        return Err(S3Error::InvalidRequest("bucket name must be 3-63 chars".into()));
    }
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(S3Error::InvalidRequest("bucket name: lowercase, digits, hyphens only".into()));
    }
    if name.starts_with('-') || name.ends_with('-') {
        return Err(S3Error::InvalidRequest("bucket name cannot start/end with hyphen".into()));
    }
    Ok(())
}
