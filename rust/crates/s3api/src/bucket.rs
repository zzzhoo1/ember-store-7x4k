use axum::{extract::Path, http::StatusCode, response::IntoResponse};
use crate::error::S3Error;

pub async fn list_buckets() -> impl IntoResponse {
    // TODO: query metadata store and return XML bucket list
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListAllMyBucketsResult>
  <Owner><ID>admin</ID><DisplayName>admin</DisplayName></Owner>
  <Buckets></Buckets>
</ListAllMyBucketsResult>"#;
    (StatusCode::OK, [("content-type", "application/xml")], xml)
}

pub async fn create_bucket(Path(bucket): Path<String>) -> impl IntoResponse {
    // TODO: validate name, create in metadata store
    tracing::info!(bucket, "CreateBucket");
    StatusCode::OK
}

pub async fn delete_bucket(Path(bucket): Path<String>) -> impl IntoResponse {
    tracing::info!(bucket, "DeleteBucket");
    StatusCode::NO_CONTENT
}

pub async fn head_bucket(Path(bucket): Path<String>) -> impl IntoResponse {
    tracing::info!(bucket, "HeadBucket");
    StatusCode::OK
}
