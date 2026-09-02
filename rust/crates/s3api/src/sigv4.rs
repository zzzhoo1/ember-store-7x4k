//! AWS Signature Version 4 verification
//! Ref: https://docs.aws.amazon.com/general/latest/gr/sigv4-create-canonical-request.html

use hmac::{Hmac, Mac};
use sha2::Sha256;
use hex::encode;

type HmacSha256 = Hmac<Sha256>;

pub fn sign(key: &[u8], msg: &str) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(msg.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

pub fn derive_signing_key(secret: &str, date: &str, region: &str, service: &str) -> Vec<u8> {
    let k_secret  = format!("AWS4{secret}");
    let k_date    = sign(k_secret.as_bytes(), date);
    let k_region  = sign(&k_date, region);
    let k_service = sign(&k_region, service);
    sign(&k_service, "aws4_request")
}

pub fn verify_signature(
    access_key: &str,
    secret_key: &str,
    string_to_sign: &str,
    date: &str,
    region: &str,
    provided_sig: &str,
) -> bool {
    let key = derive_signing_key(secret_key, date, region, "s3");
    let sig = encode(sign(&key, string_to_sign));
    sig == provided_sig
}
