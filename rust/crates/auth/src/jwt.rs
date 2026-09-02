use anyhow::Result;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use chrono::Utc;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub:  String,
    pub exp:  i64,
    pub role: String,  // "admin" | "user"
}

pub fn generate(secret: &str, username: &str, role: &str) -> Result<String> {
    let claims = Claims {
        sub:  username.to_string(),
        exp:  Utc::now().timestamp() + 86400,
        role: role.to_string(),
    };
    Ok(encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )?)
}

pub fn verify(secret: &str, token: &str) -> Result<Claims> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )?;
    Ok(data.claims)
}
