use std::path::Path;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::paths::registry_file;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProfileRecord {
    pub id: String,
    pub label: String,
    pub email: Option<String>,
    pub account_id: Option<String>,
    pub plan_type: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProfileRegistry {
    pub version: u32,
    pub active_profile: Option<String>,
    pub profiles: Vec<ProfileRecord>,
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self {
            version: 1,
            active_profile: None,
            profiles: Vec::new(),
        }
    }
}

impl ProfileRegistry {
    pub fn load(codex_home: &Path) -> Result<Self> {
        let path = registry_file(codex_home);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("failed to parse registry {}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error)
                .with_context(|| format!("failed to read registry {}", path.display())),
        }
    }

    pub fn save(&self, codex_home: &Path) -> Result<()> {
        let path = registry_file(codex_home);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create registry parent {}", parent.display())
            })?;
        }
        let json = serde_json::to_vec_pretty(self).context("failed to serialize registry")?;
        std::fs::write(&path, json)
            .with_context(|| format!("failed to write registry {}", path.display()))
    }

    pub fn add(&mut self, record: ProfileRecord) -> Result<()> {
        let id = Self::sanitize_profile_id(&record.id);
        if id.is_empty() {
            bail!("profile id must contain at least one ASCII letter or digit");
        }
        if self.profiles.iter().any(|existing| existing.id == id) {
            bail!("profile {id} already exists");
        }

        let mut stored = record;
        stored.id = id;
        self.profiles.push(stored);
        self.profiles.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(())
    }

    pub fn set_active_profile(&mut self, profile_id: Option<&str>) -> Result<()> {
        match profile_id {
            Some(profile_id) => {
                let normalized = Self::sanitize_profile_id(profile_id);
                if !self.profiles.iter().any(|profile| profile.id == normalized) {
                    bail!("profile {profile_id} is missing");
                }
                self.active_profile = Some(normalized);
            }
            None => self.active_profile = None,
        }
        Ok(())
    }

    pub fn sanitize_profile_id(input: &str) -> String {
        let mut out = String::new();
        let mut last_was_dash = false;

        for ch in input.chars() {
            let lowered = ch.to_ascii_lowercase();
            if lowered.is_ascii_alphanumeric() {
                out.push(lowered);
                last_was_dash = false;
            } else if !out.is_empty() && !last_was_dash {
                out.push('-');
                last_was_dash = true;
            }
        }

        while out.ends_with('-') {
            out.pop();
        }

        out
    }
}
