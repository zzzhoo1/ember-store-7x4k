//! IAM policy evaluation (default-deny, S3-compatible)
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Effect { Allow, Deny }

#[derive(Debug, Clone)]
pub struct Statement {
    pub effect:   Effect,
    pub actions:  Vec<String>, // e.g. ["s3:GetObject", "s3:*"]
    pub resources: Vec<String>, // e.g. ["arn:aws:s3:::bucket/*"]
}

#[derive(Debug, Clone, Default)]
pub struct Policy {
    pub statements: Vec<Statement>,
}

impl Policy {
    /// Returns true if the action on resource is allowed
    pub fn evaluate(&self, action: &str, resource: &str) -> bool {
        let mut allowed = false;
        for stmt in &self.statements {
            let action_match = stmt.actions.iter().any(|a| glob_match(a, action));
            let resource_match = stmt.resources.iter().any(|r| glob_match(r, resource));
            if action_match && resource_match {
                match stmt.effect {
                    Effect::Deny  => return false, // explicit deny wins
                    Effect::Allow => allowed = true,
                }
            }
        }
        allowed
    }
}

fn glob_match(pattern: &str, value: &str) -> bool {
    if pattern == "*" { return true; }
    if pattern.ends_with('*') {
        value.starts_with(&pattern[..pattern.len()-1])
    } else {
        pattern == value
    }
}
