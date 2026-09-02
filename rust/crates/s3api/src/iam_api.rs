//! Dashboard IAM REST API
//! GET/POST/DELETE /api/v1/iam/users
//! GET/POST/DELETE /api/v1/iam/groups
//! GET/POST/DELETE /api/v1/iam/policies
//! POST /api/v1/iam/users/{name}/attach-policy

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use crate::error::S3Error;
use crate::object::S3State;
use vaults3_metadata::types::{IamUser, IamPolicy};

#[derive(Deserialize)]
pub struct CreateUserReq {
    pub access_key: String,
    pub secret_key: String,
}

#[derive(Deserialize)]
pub struct CreatePolicyReq {
    pub name:     String,
    pub document: serde_json::Value,
}

#[derive(Deserialize)]
pub struct AttachPolicyReq {
    pub policy_name: String,
}

pub async fn list_users(
    State(state): State<S3State>,
) -> Result<impl IntoResponse, S3Error> {
    let users = state.metadata.list_iam_users()?;
    Ok(Json(users))
}

pub async fn create_user(
    State(state): State<S3State>,
    Path(name): Path<String>,
    Json(req): Json<CreateUserReq>,
) -> Result<impl IntoResponse, S3Error> {
    let user = IamUser {
        name:        name.clone(),
        access_key:  req.access_key,
        secret_key:  req.secret_key,
        policies:    vec![],
        active:      true,
        created_at:  chrono::Utc::now(),
    };
    state.metadata.put_iam_user(&user)?;
    tracing::info!(name, "IAM CreateUser ok");
    Ok(StatusCode::CREATED)
}

pub async fn delete_user(
    State(state): State<S3State>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.delete_iam_user(&name)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn attach_policy(
    State(state): State<S3State>,
    Path(name): Path<String>,
    Json(req): Json<AttachPolicyReq>,
) -> Result<impl IntoResponse, S3Error> {
    let mut user = state.metadata.get_iam_user(&name)?
        .ok_or(S3Error::NoSuchKey)?;
    if !user.policies.contains(&req.policy_name) {
        user.policies.push(req.policy_name);
    }
    state.metadata.put_iam_user(&user)?;
    Ok(StatusCode::OK)
}

pub async fn list_policies(
    State(state): State<S3State>,
) -> Result<impl IntoResponse, S3Error> {
    let policies = state.metadata.list_iam_policies()?;
    Ok(Json(policies))
}

pub async fn create_policy(
    State(state): State<S3State>,
    Json(req): Json<CreatePolicyReq>,
) -> Result<impl IntoResponse, S3Error> {
    let p = IamPolicy {
        name:     req.name.clone(),
        document: req.document.to_string(),
        created_at: chrono::Utc::now(),
    };
    state.metadata.put_iam_policy(&p)?;
    tracing::info!(name = req.name, "IAM CreatePolicy ok");
    Ok(StatusCode::CREATED)
}

pub async fn delete_policy(
    State(state): State<S3State>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, S3Error> {
    state.metadata.delete_iam_policy(&name)?;
    Ok(StatusCode::NO_CONTENT)
}
