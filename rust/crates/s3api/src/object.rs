use axum::{
    body::Body,
    extract::{Path, Request},
    http::StatusCode,
    response::IntoResponse,
};

pub async fn put_object(
    Path((bucket, key)): Path<(String, String)>,
    req: Request<Body>,
) -> impl IntoResponse {
    tracing::info!(bucket, key, "PutObject");
    // TODO: SigV4 auth → stream body → storage engine → metadata write
    StatusCode::OK
}

pub async fn get_object(
    Path((bucket, key)): Path<(String, String)>,
) -> impl IntoResponse {
    tracing::info!(bucket, key, "GetObject");
    // TODO: metadata lookup → storage read → optional zstd decompress → stream response
    StatusCode::NOT_IMPLEMENTED
}

pub async fn delete_object(
    Path((bucket, key)): Path<(String, String)>,
) -> impl IntoResponse {
    tracing::info!(bucket, key, "DeleteObject");
    StatusCode::NO_CONTENT
}

pub async fn head_object(
    Path((bucket, key)): Path<(String, String)>,
) -> impl IntoResponse {
    tracing::info!(bucket, key, "HeadObject");
    StatusCode::OK
}

pub async fn list_objects_v2(
    Path(bucket): Path<String>,
) -> impl IntoResponse {
    tracing::info!(bucket, "ListObjectsV2");
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult><Name>{bucket}</Name><KeyCount>0</KeyCount><MaxKeys>1000</MaxKeys><IsTruncated>false</IsTruncated></ListBucketResult>"#
    );
    (StatusCode::OK, [("content-type", "application/xml")], xml)
}
