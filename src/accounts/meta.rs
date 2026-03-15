use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::paths::profile_meta_file;

use super::registry::ProfileRecord;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProfileMetadata {
    pub label: String,
    pub email: Option<String>,
    pub account_id: Option<String>,
    pub plan_type: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

impl ProfileMetadata {
    pub fn from_record(record: &ProfileRecord) -> Self {
        Self {
            label: record.label.clone(),
            email: record.email.clone(),
            account_id: record.account_id.clone(),
            plan_type: record.plan_type.clone(),
            created_at: record.created_at,
            last_used_at: record.last_used_at,
        }
    }

    pub fn save(&self, profile_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(profile_dir).with_context(|| {
            format!("failed to create profile directory {}", profile_dir.display())
        })?;
        let path = profile_dir.join("meta.json");
        write_json_file(&path, self)
    }

    pub fn load(profile_dir: &Path) -> Result<Self> {
        let path = profile_dir.join("meta.json");
        let bytes = std::fs::read(&path)
            .with_context(|| format!("failed to read profile metadata {}", path.display()))?;
        serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse profile metadata {}", path.display()))
    }

    pub fn save_for_profile(&self, codex_home: &Path, profile_id: &str) -> Result<()> {
        let path = profile_meta_file(codex_home, profile_id);
        let profile_dir = path
            .parent()
            .context("profile metadata file should have a parent directory")?;
        self.save(profile_dir)
    }
}

fn write_json_file<T>(path: &Path, value: &T) -> Result<()>
where
    T: Serialize,
{
    let json = serde_json::to_vec_pretty(value).context("failed to serialize JSON")?;
    std::fs::write(path, json).with_context(|| format!("failed to write {}", path.display()))
}
