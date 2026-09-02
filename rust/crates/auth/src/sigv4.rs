//! SigV4 request authentication
use anyhow::{Result, anyhow};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub fn derive_signing_key(secret: &str, date: &str, region: &str, service: &str) -> Vec<u8> {
    let sign = |key: &[u8], msg: &str| -> Vec<u8> {
        let mut mac = HmacSha256::new_from_slice(key).unwrap();
        mac.update(msg.as_bytes());
        mac.finalize().into_bytes().to_vec()
    };
    let k_date    = sign(format!("AWS4{secret}").as_bytes(), date);
    let k_region  = sign(&k_date, region);
    let k_service = sign(&k_region, service);
    sign(&k_service, "aws4_request")
}

pub fn verify(secret: &str, string_to_sign: &str, date: &str, provided_sig: &str) -> Result<bool> {
    let key = derive_signing_key(secret, date, "us-east-1", "s3");
    let mut mac = HmacSha256::new_from_slice(&key)
        .map_err(|e| anyhow!("hmac key error: {e}"))?;
    mac.update(string_to_sign.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    Ok(sig == provided_sig)
}
