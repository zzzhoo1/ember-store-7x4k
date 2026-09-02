//! IAM policy engine — default-deny, S3-compatible
//! Supports: Allow/Deny effects, wildcard actions/resources,
//! StringEquals / StringLike / IpAddress condition operators,
//! policy variables ${aws:username}

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub enum Effect { Allow, Deny }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Condition {
    #[serde(default)]
    pub string_equals: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub string_like:   HashMap<String, Vec<String>>,
    #[serde(default)]
    pub ip_address:    HashMap<String, Vec<String>>,
    #[serde(default)]
    pub date_less_than: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Statement {
    pub effect:    Effect,
    #[serde(default)]
    pub sid:       String,
    pub action:    OneOrMany,
    pub resource:  OneOrMany,
    #[serde(default)]
    pub condition: Condition,
    #[serde(default)]
    pub principal: Option<OneOrMany>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}
impl OneOrMany {
    pub fn items(&self) -> Vec<&str> {
        match self {
            OneOrMany::One(s)  => vec![s.as_str()],
            OneOrMany::Many(v) => v.iter().map(|s| s.as_str()).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Policy {
    #[serde(default = "default_version")]
    pub version:    String,
    #[serde(default)]
    pub statement:  Vec<Statement>,
}
fn default_version() -> String { "2012-10-17".into() }

#[derive(Debug, Clone)]
pub struct EvalContext<'a> {
    pub action:   &'a str,          // e.g. "s3:GetObject"
    pub resource: &'a str,          // e.g. "arn:aws:s3:::bucket/key"
    pub username: &'a str,
    pub source_ip: Option<&'a str>,
}

impl Policy {
    pub fn evaluate(&self, ctx: &EvalContext) -> bool {
        let mut allowed = false;
        for stmt in &self.statement {
            if !matches_actions(&stmt.action, ctx.action)     { continue; }
            if !matches_resources(&stmt.resource, ctx.resource, ctx.username) { continue; }
            if !matches_conditions(&stmt.condition, ctx)      { continue; }
            match stmt.effect {
                Effect::Deny  => return false,
                Effect::Allow => allowed = true,
            }
        }
        allowed
    }
}

fn matches_actions(actions: &OneOrMany, action: &str) -> bool {
    actions.items().iter().any(|a| glob(a, action))
}

fn matches_resources(resources: &OneOrMany, resource: &str, username: &str) -> bool {
    resources.items().iter().any(|r| {
        let expanded = r.replace("${aws:username}", username)
                        .replace("${aws:userid}",   username);
        glob(&expanded, resource)
    })
}

fn matches_conditions(cond: &Condition, ctx: &EvalContext) -> bool {
    for (key, vals) in &cond.string_equals {
        let actual = ctx_var(ctx, key);
        if !vals.iter().any(|v| v == actual) { return false; }
    }
    for (key, vals) in &cond.string_like {
        let actual = ctx_var(ctx, key);
        if !vals.iter().any(|v| glob(v, actual)) { return false; }
    }
    for (key, cidr_list) in &cond.ip_address {
        if key.to_lowercase().contains("sourceip") {
            if let Some(ip) = ctx.source_ip {
                if !cidr_list.iter().any(|cidr| ip_in_cidr(ip, cidr)) { return false; }
            }
        }
    }
    true
}

fn ctx_var<'a>(ctx: &'a EvalContext, key: &str) -> &'a str {
    match key {
        "aws:username" | "aws:userid" => ctx.username,
        "aws:SourceIp"                => ctx.source_ip.unwrap_or(""),
        _                             => "",
    }
}

/// Simple glob: supports `*` (any sequence) and `?` (any single char)
pub fn glob(pattern: &str, value: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let v: Vec<char> = value.chars().collect();
    glob_match(&p, &v)
}

fn glob_match(p: &[char], v: &[char]) -> bool {
    match (p.first(), v.first()) {
        (None, None)       => true,
        (Some(&'*'), _)    => glob_match(&p[1..], v) || (!v.is_empty() && glob_match(p, &v[1..])),
        (Some(&'?'), Some(_)) => glob_match(&p[1..], &v[1..]),
        (Some(a), Some(b)) if a == b => glob_match(&p[1..], &v[1..]),
        _                  => false,
    }
}

/// Minimal CIDR check (IPv4 only for now)
fn ip_in_cidr(ip: &str, cidr: &str) -> bool {
    if let Some(pos) = cidr.find('/') {
        let base = &cidr[..pos];
        let prefix: u32 = cidr[pos+1..].parse().unwrap_or(32);
        let to_u32 = |s: &str| -> Option<u32> {
            let parts: Vec<u32> = s.split('.')
                .filter_map(|p| p.parse().ok()).collect();
            if parts.len() != 4 { return None; }
            Some((parts[0] << 24) | (parts[1] << 16) | (parts[2] << 8) | parts[3])
        };
        if let (Some(ip_n), Some(base_n)) = (to_u32(ip), to_u32(base)) {
            let mask = if prefix == 0 { 0u32 } else { !0u32 << (32 - prefix) };
            return (ip_n & mask) == (base_n & mask);
        }
    }
    ip == cidr
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_allow_get_object() {
        let policy: Policy = serde_json::from_str(r#"{
            "Statement": [{
                "Effect": "Allow",
                "Action": "s3:GetObject",
                "Resource": "arn:aws:s3:::my-bucket/*"
            }]
        }"#).unwrap();
        let ctx = EvalContext {
            action: "s3:GetObject",
            resource: "arn:aws:s3:::my-bucket/file.txt",
            username: "alice",
            source_ip: None,
        };
        assert!(policy.evaluate(&ctx));
    }
    #[test]
    fn test_explicit_deny_wins() {
        let policy: Policy = serde_json::from_str(r#"{
            "Statement": [
                {"Effect":"Allow","Action":"s3:*","Resource":"*"},
                {"Effect":"Deny", "Action":"s3:DeleteObject","Resource":"*"}
            ]
        }"#).unwrap();
        let ctx = EvalContext {
            action: "s3:DeleteObject",
            resource: "arn:aws:s3:::bucket/key",
            username: "alice",
            source_ip: None,
        };
        assert!(!policy.evaluate(&ctx));
    }
}
