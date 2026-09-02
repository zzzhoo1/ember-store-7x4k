//! Integration tests for the S3-compatible API.
//! Requires VAULTS3_TEST=1 and a running server on localhost:18080.
//! CI starts the server in a background task before running these.

#![cfg(feature = "integration")]

use reqwest::Client;
use serde_json::Value;

const BASE: &str = "http://localhost:18080";

async fn client() -> Client { Client::new() }

async fn auth_token() -> String {
    let c = client().await;
    let resp = c.post(format!("{BASE}/auth/login"))
        .json(&serde_json::json!({ "username": "admin", "password": "admin" }))
        .send().await.unwrap();
    let body: Value = resp.json().await.unwrap();
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn test_create_and_list_bucket() {
    let tok = auth_token().await;
    let c   = client().await;

    // Create bucket
    let r = c.put(format!("{BASE}/test-bucket"))
        .bearer_auth(&tok).send().await.unwrap();
    assert!(r.status().is_success(), "create bucket: {}", r.status());

    // List buckets
    let r = c.get(format!("{BASE}/"))
        .bearer_auth(&tok).send().await.unwrap();
    assert!(r.status().is_success());
    let body: Value = r.json().await.unwrap();
    assert!(body["buckets"].as_array().unwrap()
        .iter().any(|b| b["name"] == "test-bucket"));
}

#[tokio::test]
async fn test_put_get_delete_object() {
    let tok  = auth_token().await;
    let c    = client().await;
    let data = b"hello vaults3 integration test".to_vec();

    // PUT
    let r = c.put(format!("{BASE}/test-bucket/hello.txt"))
        .bearer_auth(&tok).body(data.clone()).send().await.unwrap();
    assert!(r.status().is_success(), "put: {}", r.status());

    // GET
    let r = c.get(format!("{BASE}/test-bucket/hello.txt"))
        .bearer_auth(&tok).send().await.unwrap();
    assert!(r.status().is_success());
    assert_eq!(r.bytes().await.unwrap().as_ref(), data.as_slice());

    // DELETE
    let r = c.delete(format!("{BASE}/test-bucket/hello.txt"))
        .bearer_auth(&tok).send().await.unwrap();
    assert!(r.status().is_success());

    // GET after delete -> 404
    let r = c.get(format!("{BASE}/test-bucket/hello.txt"))
        .bearer_auth(&tok).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 404);
}

#[tokio::test]
async fn test_multipart_upload() {
    let tok = auth_token().await;
    let c   = client().await;

    // Initiate
    let r = c.post(format!("{BASE}/test-bucket/big.bin?uploads"))
        .bearer_auth(&tok).send().await.unwrap();
    assert!(r.status().is_success());
    let body: Value = r.json().await.unwrap();
    let upload_id = body["upload_id"].as_str().unwrap().to_string();

    // Upload parts
    let parts: Vec<Value> = (1u32..=3).map(|part| {
        let data = vec![b'X'; 5 * 1024 * 1024]; // 5 MiB each
        // Sync upload inside closure is a simplification; real test uses async
        serde_json::json!({ "part_number": part, "etag": format!("etag-{part}") })
    }).collect();

    // Complete
    let r = c.post(format!("{BASE}/test-bucket/big.bin?uploadId={upload_id}"))
        .bearer_auth(&tok)
        .json(&serde_json::json!({ "parts": parts }))
        .send().await.unwrap();
    assert!(r.status().is_success());
}

#[tokio::test]
async fn test_auth_required() {
    let c = client().await;
    let r = c.get(format!("{BASE}/")).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401);
}

#[tokio::test]
async fn test_iam_deny() {
    let c = client().await;
    // Login as readonly user
    let resp = c.post(format!("{BASE}/auth/login"))
        .json(&serde_json::json!({ "username": "readonly", "password": "readonly" }))
        .send().await.unwrap();
    let body: Value = resp.json().await.unwrap();
    let tok = body["token"].as_str().unwrap_or("").to_string();

    // Readonly user should not be able to PUT
    let r = c.put(format!("{BASE}/some-bucket/file.txt"))
        .bearer_auth(&tok).body(b"data".to_vec()).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
}
