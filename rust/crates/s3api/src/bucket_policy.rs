use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use bytes::Bytes;
use crate::error::S3Error;
use crate::object::S3State;

/// PUT /{bucket}?policy
pub async fn put_bucket_policy(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
    body: Bytes,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    let policy_str = String::from_utf8(body.to_vec())
        .map_err(|_| S3Error::InvalidRequest("invalid UTF-8 in policy".into()))?;
    // Validate it's parseable JSON
    serde_json::from_str::<serde_json::Value>(&policy_str)
        .map_err(|e| S3Error::InvalidRequest(format!("invalid policy JSON: {e}")))?;
    state.metadata.put_bucket_policy(&bucket, &policy_str)?;
    tracing::info!(bucket, "PutBucketPolicy ok");
    Ok(StatusCode::NO_CONTENT)
}

/// GET /{bucket}?policy
pub async fn get_bucket_policy(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.get_bucket(&bucket)?.ok_or(S3Error::NoSuchBucket)?;
    match state.metadata.get_bucket_policy(&bucket)? {
        Some(policy) => Ok((
            StatusCode::OK,
            [("content-type", "application/json")],
            policy,
        ).into_response()),
        None => Err(S3Error::NoSuchBucketPolicy),
    }
}

/// DELETE /{bucket}?policy
pub async fn delete_bucket_policy(
    State(state): State<S3State>,
    Path(bucket): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.delete_bucket_policy(&bucket)?;
    Ok(StatusCode::NO_CONTENT)
}
