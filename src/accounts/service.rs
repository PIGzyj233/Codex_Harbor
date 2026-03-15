use std::path::Path;

use anyhow::{Context, Result, anyhow};
use chrono::Utc;

use crate::auth::AuthDotJson;
use crate::paths::{profile_auth_file, profile_dir};

use super::{ProfileMetadata, ProfileRecord, ProfileRegistry};

pub async fn finalize_added_profile(
    codex_home: &Path,
    profile_id: &str,
    auth: AuthDotJson,
) -> Result<()> {
    let id = ProfileRegistry::sanitize_profile_id(profile_id);
    if id.is_empty() {
        return Err(anyhow!(
            "profile id must contain at least one ASCII letter or digit"
        ));
    }

    let record = profile_record_from_auth(&id, &auth);
    let auth_path = profile_auth_file(codex_home, &id);
    let profile_path = profile_dir(codex_home, &id);
    let mut registry = ProfileRegistry::load(codex_home)?;
    registry.add(record.clone())?;

    tokio::fs::create_dir_all(&profile_path)
        .await
        .with_context(|| format!("failed to create {}", profile_path.display()))?;
    let auth_json = serde_json::to_vec_pretty(&auth).context("failed to serialize auth.json")?;
    tokio::fs::write(&auth_path, auth_json)
        .await
        .with_context(|| format!("failed to write {}", auth_path.display()))?;

    ProfileMetadata::from_record(&record).save(profile_path.as_path())?;

    registry.save(codex_home)?;
    Ok(())
}

pub async fn remove_profile(codex_home: &Path, profile_id: &str) -> Result<()> {
    let id = ProfileRegistry::sanitize_profile_id(profile_id);
    let mut registry = ProfileRegistry::load(codex_home)?;
    let original_len = registry.profiles.len();
    if !registry.profiles.iter().any(|profile| profile.id == id) {
        return Err(anyhow!("profile {profile_id} is missing"));
    }

    let profile_path = profile_dir(codex_home, &id);
    match tokio::fs::remove_dir_all(&profile_path).await {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to remove {}", profile_path.display()));
        }
    }

    registry.profiles.retain(|profile| profile.id != id);
    debug_assert_eq!(registry.profiles.len() + 1, original_len);
    if registry.active_profile.as_deref() == Some(id.as_str()) {
        registry.active_profile = None;
    }
    registry.save(codex_home)?;
    Ok(())
}

fn profile_record_from_auth(profile_id: &str, auth: &AuthDotJson) -> ProfileRecord {
    let tokens = auth.tokens.as_ref();
    let id_token = tokens.as_ref().map(|tokens| &tokens.id_token);
    ProfileRecord {
        id: profile_id.to_string(),
        label: profile_id.to_string(),
        email: id_token.and_then(|token| token.email.clone()),
        account_id: tokens.and_then(|tokens| tokens.account_id.clone()),
        plan_type: id_token.and_then(|token| token.chatgpt_plan_type.clone()),
        created_at: auth.last_refresh.unwrap_or_else(Utc::now),
        last_used_at: None,
    }
}
