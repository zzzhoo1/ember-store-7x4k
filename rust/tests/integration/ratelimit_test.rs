//! Integration test: verify rate limiter rejects excess requests.

#![cfg(feature = "integration")]

use reqwest::Client;

const BASE: &str = "http://localhost:18080";

#[tokio::test]
async fn rate_limit_triggers() {
    let c   = Client::new();
    let tok = {
        let resp = c.post(format!("{BASE}/auth/login"))
            .json(&serde_json::json!({"username":"admin","password":"admin"}))
            .send().await.unwrap();
        let body: serde_json::Value = resp.json().await.unwrap();
        body["token"].as_str().unwrap().to_string()
    };

    // Fire 200 rapid requests — at least some must get 429
    let mut got_429 = false;
    for _ in 0..200 {
        let r = c.get(format!("{BASE}/"))
            .bearer_auth(&tok).send().await.unwrap();
        if r.status().as_u16() == 429 { got_429 = true; break; }
    }
    assert!(got_429, "expected at least one 429 from rate limiter");
}
