use axum::{http::StatusCode, response::{IntoResponse, Response}};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum S3Error {
    #[error("NoSuchBucket")]        NoSuchBucket,
    #[error("NoSuchKey")]           NoSuchKey,
    #[error("NoSuchBucketPolicy")] NoSuchBucketPolicy,
    #[error("BucketAlreadyExists")] BucketAlreadyExists,
    #[error("AccessDenied")]        AccessDenied,
    #[error("TooManyRequests")]     TooManyRequests,
    #[error("InvalidRequest: {0}")] InvalidRequest(String),
    #[error("InternalError: {0}")] Internal(#[from] anyhow::Error),
}

impl IntoResponse for S3Error {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            S3Error::NoSuchBucket       => (StatusCode::NOT_FOUND,               "NoSuchBucket"),
            S3Error::NoSuchKey          => (StatusCode::NOT_FOUND,               "NoSuchKey"),
            S3Error::NoSuchBucketPolicy => (StatusCode::NOT_FOUND,               "NoSuchBucketPolicy"),
            S3Error::BucketAlreadyExists => (StatusCode::CONFLICT,               "BucketAlreadyExists"),
            S3Error::AccessDenied       => (StatusCode::FORBIDDEN,               "AccessDenied"),
            S3Error::TooManyRequests    => (StatusCode::TOO_MANY_REQUESTS,       "SlowDown"),
            S3Error::InvalidRequest(_)  => (StatusCode::BAD_REQUEST,             "InvalidArgument"),
            S3Error::Internal(_)        => (StatusCode::INTERNAL_SERVER_ERROR,   "InternalError"),
        };
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code><Message>{self}</Message></Error>"
        );
        (status, [("content-type", "application/xml")], xml).into_response()
    }
}
