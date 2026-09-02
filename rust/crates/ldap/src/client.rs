//! LDAP authentication + group membership lookup.
//! Flow: bind as service account → search user DN → bind as user (verify password)
//!       → fetch memberOf attributes → map to VaultS3 IAM roles.

use anyhow::{anyhow, Result};
use ldap3::{Ldap, LdapConnAsync, LdapConnSettings, Scope, SearchEntry};
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};
use crate::mapper::{LdapUserInfo, map_groups_to_roles};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapConfig {
    pub url:            String,   // ldaps://ldap.corp.example.com:636
    pub bind_dn:        String,   // cn=svc-vaults3,ou=service,dc=corp,dc=example,dc=com
    pub bind_password:  String,
    pub base_dn:        String,   // dc=corp,dc=example,dc=com
    pub user_filter:    String,   // (sAMAccountName={username})  or  (uid={username})
    pub group_attr:     String,   // memberOf
    pub tls_no_verify:  bool,
}

pub struct LdapAuth {
    cfg: LdapConfig,
}

impl LdapAuth {
    pub fn new(cfg: LdapConfig) -> Self { Self { cfg } }

    /// Authenticate `username`/`password` and return user info + IAM roles.
    pub async fn authenticate(&self, username: &str, password: &str) -> Result<LdapUserInfo> {
        let settings = LdapConnSettings::new().set_no_tls_verify(self.cfg.tls_no_verify);
        let (conn, mut ldap) = LdapConnAsync::with_settings(settings, &self.cfg.url).await?;
        ldap3::drive!(conn);

        // Step 1: service-account bind
        ldap.simple_bind(&self.cfg.bind_dn, &self.cfg.bind_password).await?.success()?;
        debug!("service bind ok");

        // Step 2: search for user DN
        let filter = self.cfg.user_filter.replace("{username}", username);
        let attrs  = vec!["dn", "cn", "mail", &self.cfg.group_attr];
        let (entries, _) = ldap
            .search(&self.cfg.base_dn, Scope::Subtree, &filter, attrs)
            .await?.success()?;

        let entry = entries.into_iter().next()
            .ok_or_else(|| anyhow!("user '{}' not found in LDAP", username))?;
        let se    = SearchEntry::construct(entry);
        let dn    = se.dn.clone();
        debug!(dn, "user DN found");

        // Step 3: bind as user to verify password
        ldap.simple_bind(&dn, password).await?.success()
            .map_err(|_| anyhow!("invalid credentials for '{}'", username))?;

        // Step 4: collect groups
        let groups: Vec<String> = se.attrs
            .get(&self.cfg.group_attr)
            .cloned()
            .unwrap_or_default();
        let display_name = se.attrs.get("cn").and_then(|v| v.first()).cloned()
            .unwrap_or_else(|| username.to_string());
        let email = se.attrs.get("mail").and_then(|v| v.first()).cloned()
            .unwrap_or_default();

        let roles = map_groups_to_roles(&groups);
        ldap.unbind().await?;

        Ok(LdapUserInfo { username: username.to_string(), display_name, email, dn, groups, roles })
    }
}
