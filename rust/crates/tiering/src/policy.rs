use chrono::Duration;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TierTarget {
    Hot,              // NVMe / local SSD
    Warm,             // HDD / network block store
    Cold,             // object store (S3-compatible remote)
    GlacierArchive,   // tape / deep cold
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierRule {
    pub name:            String,
    pub prefix:          Option<String>,
    /// Move to this tier after object has not been accessed for `days_since_last_access` days
    pub days_since_last_access: Option<u32>,
    /// Move to this tier after object was created `days_since_creation` days ago
    pub days_since_creation:    Option<u32>,
    pub target_tier:    TierTarget,
    pub enabled:        bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TieringPolicy {
    pub bucket:  String,
    pub rules:   Vec<TierRule>,
}

impl TierRule {
    /// Returns true if this rule should fire given last-access age and creation age.
    pub fn matches(&self, prefix: &str, access_age: Duration, creation_age: Duration) -> bool {
        if !self.enabled { return false; }
        if let Some(p) = &self.prefix {
            if !prefix.starts_with(p.as_str()) { return false; }
        }
        if let Some(d) = self.days_since_last_access {
            if access_age < Duration::days(d as i64) { return false; }
        }
        if let Some(d) = self.days_since_creation {
            if creation_age < Duration::days(d as i64) { return false; }
        }
        true
    }
}
