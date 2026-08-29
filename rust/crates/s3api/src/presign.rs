//! SigV4 Presigned URL generation and validation
//! Ref: https://docs.aws.amazon.com/AmazonS3/latest/API/sigv4-query-string-auth.html

use anyhow::{Result, anyhow};
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use hex::encode as hex_encode;
use std::collections::BTreeMap;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct PresignInput<'a> {
    pub access_key:  &'a str,
    pub secret_key:  &'a str,
    pub region:      &'a str,
    pub bucket:      &'a str,
    pub key:         &'a str,
    pub method:      &'a str,   // "GET" | "PUT"
    pub expires_secs: u64,
    pub endpoint:    &'a str,   // e.g. "http://localhost:9000"
}

pub fn generate(input: &PresignInput) -> String {
    let now     = Utc::now();
    let date    = now.format("%Y%m%d").to_string();
    let datetime = now.format("%Y%m%dT%H%M%SZ").to_string();

    let scope   = format!("{date}/{}/s3/aws4_request", input.region);
    let host    = input.endpoint
        .trim_start_matches("http://")
        .trim_start_matches("https://");

    let mut query: BTreeMap<&str, String> = BTreeMap::new();
    query.insert("X-Amz-Algorithm",     "AWS4-HMAC-SHA256".into());
    query.insert("X-Amz-Credential",    format!("{}/{scope}", input.access_key));
    query.insert("X-Amz-Date",          datetime.clone());
    query.insert("X-Amz-Expires",       input.expires_secs.to_string());
    query.insert("X-Amz-SignedHeaders", "host".into());

    let query_str: String = query.iter()
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let canonical = format!(
        "{method}\n/{bucket}/{key}\n{qs}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD",
        method = input.method,
        bucket = input.bucket,
        key    = input.key,
        qs     = query_str,
        host   = host,
    );

    let canon_hash = sha256_hex(canonical.as_bytes());
    let sts = format!("AWS4-HMAC-SHA256\n{datetime}\n{scope}\n{canon_hash}");

    let sig_key  = derive_key(input.secret_key, &date, input.region);
    let sig      = hex_encode(hmac_sign(&sig_key, sts.as_bytes()));

    format!(
        "{ep}/{bucket}/{key}?{qs}&X-Amz-Signature={sig}",
        ep     = input.endpoint,
        bucket = input.bucket,
        key    = input.key,
        qs     = query_str,
        sig    = sig,
    )
}

/// Validate a presigned URL's signature (server-side)
pub fn validate(
    secret_key: &str,
    region:     &str,
    method:     &str,
    bucket:     &str,
    key:        &str,
    query_pairs: &BTreeMap<String, String>,
    host:       &str,
) -> Result<bool> {
    let provided_sig  = query_pairs.get("X-Amz-Signature")
        .ok_or_else(|| anyhow!("missing X-Amz-Signature"))?;
    let datetime      = query_pairs.get("X-Amz-Date")
        .ok_or_else(|| anyhow!("missing X-Amz-Date"))?;
    let expires: u64  = query_pairs.get("X-Amz-Expires")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let date          = &datetime[..8];

    // Check expiry
    let signed_at = chrono::NaiveDateTime::parse_from_str(datetime, "%Y%m%dT%H%M%SZ")
        .map(|dt| chrono::DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
        .unwrap_or_else(|_| Utc::now());
    if Utc::now().timestamp() > signed_at.timestamp() + expires as i64 {
        return Err(anyhow!("presigned URL expired"));
    }

    // Rebuild query string without X-Amz-Signature
    let qs: String = query_pairs.iter()
        .filter(|(k, _)| k.as_str() != "X-Amz-Signature")
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let scope    = format!("{date}/{region}/s3/aws4_request");
    let canonical = format!(
        "{method}\n/{bucket}/{key}\n{qs}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD"
    );
    let canon_hash = sha256_hex(canonical.as_bytes());
    let sts = format!("AWS4-HMAC-SHA256\n{datetime}\n{scope}\n{canon_hash}");

    let sig_key = derive_key(secret_key, date, region);
    let expected = hex_encode(hmac_sign(&sig_key, sts.as_bytes()));
    Ok(&expected == provided_sig)
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn derive_key(secret: &str, date: &str, region: &str) -> Vec<u8> {
    let k1 = hmac_sign(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let k2 = hmac_sign(&k1, region.as_bytes());
    let k3 = hmac_sign(&k2, b"s3");
    hmac_sign(&k3, b"aws4_request")
}

fn hmac_sign(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).unwrap();
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    hex_encode(sha2::Sha256::digest(data))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' |
            b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
