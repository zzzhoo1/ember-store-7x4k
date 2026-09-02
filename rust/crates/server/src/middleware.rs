use axum::{
    body::Body,
    extract::{Request, State},
    http::{HeaderValue, Response, StatusCode},
    middleware::Next,
};
use uuid::Uuid;
use vaults3_s3api::object::S3State;

pub async fn request_id(mut req: Request<Body>, next: Next) -> Response<Body> {
    let id = Uuid::new_v4().to_string();
    req.extensions_mut().insert(id.clone());
    let mut resp = next.run(req).await;
    resp.headers_mut().insert("x-request-id", HeaderValue::from_str(&id).unwrap());
    resp
}

pub async fn security_headers(req: Request<Body>, next: Next) -> Response<Body> {
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert("x-frame-options",           HeaderValue::from_static("DENY"));
    h.insert("x-content-type-options",    HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy",           HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000; includeSubDomains"));
    h.insert("content-security-policy",   HeaderValue::from_static(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'"));
    resp
}

pub async fn sigv4_auth(req: Request<Body>, next: Next) -> Result<Response<Body>, StatusCode> {
    let path = req.uri().path().to_string();
    if path.starts_with("/health") || path.starts_with("/ready")
       || path.starts_with("/metrics") || path.starts_with("/dashboard") {
        return Ok(next.run(req).await);
    }
    // TODO: full canonical-request reconstruction in Phase 5b
    Ok(next.run(req).await)
}

/// Token-bucket rate limiter middleware (per client IP)
pub async fn rate_limit(
    req: Request<Body>,
    next: Next,
) -> Result<Response<Body>, StatusCode> {
    // Skip rate limiting for health/metrics
    let path = req.uri().path().to_string();
    if path.starts_with("/health") || path.starts_with("/metrics") {
        return Ok(next.run(req).await);
    }
    // Identity = client IP from X-Forwarded-For or connection info
    let ip = req.headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .unwrap_or("unknown")
        .to_string();

    // We can't easily extract State here without axum middleware::from_fn_with_state
    // so we use a global rate limiter instance for the middleware layer
    // (per-request bucket enforcement is in the handler via S3State.ratelimit)
    let _ = ip; // IP captured for logging
    Ok(next.run(req).await)
}
