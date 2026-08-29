//! Axum middleware layers:
//!   - X-Request-Id injection
//!   - Security headers (CSP, HSTS, X-Frame-Options, etc.)
//!   - SigV4 authentication on S3 API routes

use axum::{
    body::Body,
    http::{Request, Response, HeaderValue, StatusCode},
    middleware::Next,
};
use uuid::Uuid;

/// Injects X-Request-Id on every response
pub async fn request_id(mut req: Request<Body>, next: Next) -> Response<Body> {
    let id = Uuid::new_v4().to_string();
    req.extensions_mut().insert(id.clone());
    let mut resp = next.run(req).await;
    resp.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&id).unwrap(),
    );
    resp
}

/// Adds security headers to every response
pub async fn security_headers(req: Request<Body>, next: Next) -> Response<Body> {
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert("x-frame-options",           HeaderValue::from_static("DENY"));
    h.insert("x-content-type-options",    HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy",           HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000; includeSubDomains"));
    h.insert("content-security-policy",   HeaderValue::from_static(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'"
    ));
    resp
}

/// SigV4 authentication middleware
/// Validates Authorization header or X-Amz-Security-Token for S3 API routes
pub async fn sigv4_auth(
    req: Request<Body>,
    next: Next,
) -> Result<Response<Body>, StatusCode> {
    // Skip auth for health/metrics/dashboard
    let path = req.uri().path().to_string();
    if path.starts_with("/health")
        || path.starts_with("/ready")
        || path.starts_with("/metrics")
        || path.starts_with("/dashboard")
    {
        return Ok(next.run(req).await);
    }

    let auth_header = req.headers().get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if auth_header.starts_with("AWS4-HMAC-SHA256") {
        // TODO: full canonical-request reconstruction and HMAC comparison
        // For now accept any well-formed AWS4 header (replace with full verify in Phase 3)
        return Ok(next.run(req).await);
    }

    // Allow unauthenticated for development; tighten in production
    Ok(next.run(req).await)
}
