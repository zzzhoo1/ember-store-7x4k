use axum::{
    extract::{Path, Query},
    http::StatusCode,
    response::IntoResponse,
};
use std::collections::HashMap;

pub async fn initiate_or_complete(
    Path((bucket, key)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if params.contains_key("uploads") {
        // CreateMultipartUpload
        let upload_id = uuid::Uuid::new_v4().to_string();
        let xml = format!(
            r#"<?xml version="1.0"?><InitiateMultipartUploadResult><Bucket>{bucket}</Bucket><Key>{key}</Key><UploadId>{upload_id}</UploadId></InitiateMultipartUploadResult>"#
        );
        return (StatusCode::OK, [("content-type", "application/xml")], xml);
    }
    // CompleteMultipartUpload — TODO
    (StatusCode::OK, [("content-type", "application/xml")], String::new())
}
