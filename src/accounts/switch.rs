use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use chrono::Utc;

use crate::paths::profile_auth_file;

use super::{ProfileMetadata, ProfileRegistry};

pub async fn use_profile(codex_home: &Path, profile_id: &str) -> Result<()> {
    let id = ProfileRegistry::sanitize_profile_id(profile_id);
    let auth_path = profile_auth_file(codex_home, &id);
    let auth_bytes = tokio::fs::read(&auth_path)
        .await
        .with_context(|| format!("failed to read {}", auth_path.display()))?;

    let mut registry = ProfileRegistry::load(codex_home)?;
    let record = registry
        .profiles
        .iter_mut()
        .find(|profile| profile.id == id)
        .ok_or_else(|| anyhow!("profile {profile_id} is missing"))?;

    write_target_auth_atomically(codex_home, &auth_bytes).await?;

    record.last_used_at = Some(Utc::now());
    let metadata = ProfileMetadata::from_record(record);
    registry.set_active_profile(Some(&id))?;
    registry.save(codex_home)?;
    metadata.save_for_profile(codex_home, &id)?;
    Ok(())
}

async fn write_target_auth_atomically(codex_home: &Path, auth_bytes: &[u8]) -> Result<()> {
    tokio::fs::create_dir_all(codex_home)
        .await
        .with_context(|| format!("failed to create {}", codex_home.display()))?;
    let target_path = target_auth_file(codex_home);
    let parent = target_path
        .parent()
        .ok_or_else(|| anyhow!("target auth path has no parent"))?;

    let temp_path = unique_temp_path(parent);
    let mut temp_file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .with_context(|| format!("failed to create temp file in {}", parent.display()))?;
    temp_file
        .write_all(auth_bytes)
        .with_context(|| format!("failed to write temp file for {}", target_path.display()))?;
    temp_file
        .flush()
        .with_context(|| format!("failed to flush temp file for {}", target_path.display()))?;
    drop(temp_file);

    tokio::fs::rename(&temp_path, &target_path)
        .await
        .with_context(|| format!("failed to replace {}", target_path.display()))
}

fn target_auth_file(codex_home: &Path) -> PathBuf {
    codex_home.join("auth.json")
}

fn unique_temp_path(parent: &Path) -> PathBuf {
    let nanos = Utc::now()
        .timestamp_nanos_opt()
        .unwrap_or_else(|| Utc::now().timestamp_micros() * 1_000);
    parent.join(format!(
        "auth.{}.{}.tmp",
        std::process::id(),
        nanos.abs()
    ))
}
