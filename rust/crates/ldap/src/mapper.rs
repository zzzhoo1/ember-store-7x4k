//! Maps LDAP group DNs to VaultS3 IAM role names.
//! Configurable via prefix matching or exact match.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapUserInfo {
    pub username:     String,
    pub display_name: String,
    pub email:        String,
    pub dn:           String,
    pub groups:       Vec<String>,
    pub roles:        Vec<String>,  // mapped VaultS3 IAM roles
}

/// Simple prefix-based mapping.
/// cn=vaults3-admin,... → "admin"
/// cn=vaults3-readonly,... → "readonly"
/// cn=vaults3-readwrite,... → "readwrite"
pub fn map_groups_to_roles(groups: &[String]) -> Vec<String> {
    let mut roles = Vec::new();
    for g in groups {
        let lower = g.to_lowercase();
        if lower.contains("vaults3-admin")     { roles.push("admin".to_string()); }
        else if lower.contains("vaults3-rw")   { roles.push("readwrite".to_string()); }
        else if lower.contains("vaults3-ro")   { roles.push("readonly".to_string()); }
    }
    if roles.is_empty() { roles.push("readonly".to_string()); }  // default
    roles.dedup();
    roles
}
