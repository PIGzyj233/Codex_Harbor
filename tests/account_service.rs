use base64::Engine;
use chrono::TimeZone;
use pretty_assertions::assert_eq;
use serde_json::json;
use tempfile::tempdir;

use codex_login_manager::accounts::{ProfileMetadata, ProfileRegistry, finalize_added_profile, remove_profile, use_profile};
use codex_login_manager::auth::{AuthDotJson, AuthMode, IdTokenInfo, TokenData};
use codex_login_manager::paths::{profile_auth_file, profile_dir};

#[tokio::test]
async fn add_profile_writes_auth_and_metadata() {
    let temp = tempdir().unwrap();

    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();

    let auth: AuthDotJson = serde_json::from_slice(
        &std::fs::read(profile_auth_file(temp.path(), "work")).unwrap(),
    )
    .unwrap();
    assert_eq!(auth, sample_auth("work"));

    let metadata = ProfileMetadata::load(profile_dir(temp.path(), "work").as_path()).unwrap();
    assert_eq!(metadata.label, "work");
    assert_eq!(metadata.email.as_deref(), Some("work@example.com"));
    assert_eq!(metadata.plan_type.as_deref(), Some("pro"));

    let registry = ProfileRegistry::load(temp.path()).unwrap();
    assert_eq!(registry.profiles.len(), 1);
    assert_eq!(registry.profiles[0].id, "work");
}

#[tokio::test]
async fn remove_profile_deletes_directory_and_registry_entry() {
    let temp = tempdir().unwrap();
    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();
    finalize_added_profile(temp.path(), "personal", sample_auth("personal"))
        .await
        .unwrap();

    remove_profile(temp.path(), "work").await.unwrap();

    assert!(!profile_dir(temp.path(), "work").exists());
    let registry = ProfileRegistry::load(temp.path()).unwrap();
    assert_eq!(registry.profiles.len(), 1);
    assert_eq!(registry.profiles[0].id, "personal");
}

#[tokio::test]
async fn use_profile_replaces_target_auth_atomically() {
    let temp = tempdir().unwrap();
    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();

    use_profile(temp.path(), "work").await.unwrap();

    let auth = std::fs::read_to_string(temp.path().join("auth.json")).unwrap();
    assert!(auth.contains("refresh_token"));

    let registry = ProfileRegistry::load(temp.path()).unwrap();
    assert_eq!(registry.active_profile.as_deref(), Some("work"));
}

#[tokio::test]
async fn active_profile_updates_only_on_success() {
    let temp = tempdir().unwrap();
    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();
    std::fs::remove_file(profile_auth_file(temp.path(), "work")).unwrap();

    let error = use_profile(temp.path(), "work").await.unwrap_err();
    assert!(error.to_string().contains("auth.json"));

    let registry = ProfileRegistry::load(temp.path()).unwrap();
    assert_eq!(registry.active_profile, None);
}

#[tokio::test]
async fn duplicate_add_does_not_overwrite_existing_profile_files() {
    let temp = tempdir().unwrap();
    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();

    let error = finalize_added_profile(temp.path(), "work", sample_auth("replacement"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("already exists"));

    let auth: AuthDotJson = serde_json::from_slice(
        &std::fs::read(profile_auth_file(temp.path(), "work")).unwrap(),
    )
    .unwrap();
    assert_eq!(auth, sample_auth("work"));

    let metadata = ProfileMetadata::load(profile_dir(temp.path(), "work").as_path()).unwrap();
    assert_eq!(metadata.email.as_deref(), Some("work@example.com"));
}

#[tokio::test]
async fn remove_failure_keeps_registry_entry() {
    let temp = tempdir().unwrap();
    finalize_added_profile(temp.path(), "work", sample_auth("work"))
        .await
        .unwrap();

    let broken_path = profile_dir(temp.path(), "work");
    std::fs::remove_dir_all(&broken_path).unwrap();
    std::fs::write(&broken_path, b"not a directory").unwrap();

    let error = remove_profile(temp.path(), "work").await.unwrap_err();
    assert!(error.to_string().contains("failed to remove"));
    std::fs::remove_file(&broken_path).unwrap();

    let registry = ProfileRegistry::load(temp.path()).unwrap();
    assert_eq!(registry.profiles.len(), 1);
    assert_eq!(registry.profiles[0].id, "work");
}

fn sample_auth(profile_id: &str) -> AuthDotJson {
    AuthDotJson {
        auth_mode: Some(AuthMode::Chatgpt),
        openai_api_key: None,
        tokens: Some(TokenData {
            id_token: IdTokenInfo {
                email: Some(format!("{profile_id}@example.com")),
                chatgpt_plan_type: Some("pro".to_string()),
                chatgpt_user_id: Some(format!("user_{profile_id}")),
                chatgpt_account_id: Some(format!("acct_{profile_id}")),
                raw_jwt: sample_jwt(profile_id),
            },
            access_token: format!("access-{profile_id}"),
            refresh_token: format!("refresh-{profile_id}"),
            account_id: Some(format!("acct_{profile_id}")),
        }),
        last_refresh: Some(chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap()),
    }
}

fn sample_jwt(profile_id: &str) -> String {
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({
            "email": format!("{profile_id}@example.com"),
            "https://api.openai.com/auth": {
                "chatgpt_plan_type": "pro",
                "chatgpt_user_id": format!("user_{profile_id}"),
                "chatgpt_account_id": format!("acct_{profile_id}")
            }
        }))
        .unwrap(),
    );
    format!("{header}.{payload}.sig")
}
