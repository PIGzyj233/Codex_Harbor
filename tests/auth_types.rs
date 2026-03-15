use std::path::PathBuf;

use base64::Engine;
use chrono::TimeZone;
use pretty_assertions::assert_eq;
use serde_json::json;
use tempfile::tempdir;

use codex_login_manager::auth::{AuthDotJson, AuthMode, IdTokenInfo, TokenData};
use codex_login_manager::paths::{
    manager_home, profile_auth_file, profile_dir, profile_meta_file, profiles_dir,
    registry_file, resolve_codex_home,
};

#[test]
fn auth_json_roundtrip_preserves_codex_shape() {
    let auth = sample_auth_json();
    let json = serde_json::to_string(&auth).unwrap();
    let decoded: AuthDotJson = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, auth);
}

#[test]
fn resolve_codex_home_canonicalizes_explicit_path() {
    let temp = tempdir().unwrap();
    let resolved = resolve_codex_home(Some(temp.path().to_path_buf())).unwrap();
    assert_eq!(resolved, temp.path().canonicalize().unwrap());
}

#[test]
fn path_helpers_build_manager_layout() {
    let codex_home = PathBuf::from("/tmp/codex-home");
    assert_eq!(
        manager_home(&codex_home),
        codex_home.join("external-login-manager")
    );
    assert_eq!(
        profiles_dir(&codex_home),
        codex_home.join("external-login-manager").join("profiles")
    );
    assert_eq!(
        registry_file(&codex_home),
        codex_home.join("external-login-manager").join("registry.json")
    );
    assert_eq!(
        profile_dir(&codex_home, "work"),
        codex_home
            .join("external-login-manager")
            .join("profiles")
            .join("work")
    );
    assert_eq!(
        profile_auth_file(&codex_home, "work"),
        codex_home
            .join("external-login-manager")
            .join("profiles")
            .join("work")
            .join("auth.json")
    );
    assert_eq!(
        profile_meta_file(&codex_home, "work"),
        codex_home
            .join("external-login-manager")
            .join("profiles")
            .join("work")
            .join("meta.json")
    );
}

fn sample_auth_json() -> AuthDotJson {
    AuthDotJson {
        auth_mode: Some(AuthMode::Chatgpt),
        openai_api_key: None,
        tokens: Some(TokenData {
            id_token: IdTokenInfo {
                email: Some("person@example.com".to_string()),
                chatgpt_plan_type: Some("pro".to_string()),
                chatgpt_user_id: Some("user_123".to_string()),
                chatgpt_account_id: Some("acct_456".to_string()),
                raw_jwt: sample_jwt(),
            },
            access_token: "access_token".to_string(),
            refresh_token: "refresh_token".to_string(),
            account_id: Some("acct_456".to_string()),
        }),
        last_refresh: Some(chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap()),
    }
}

fn sample_jwt() -> String {
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({
            "email": "person@example.com",
            "https://api.openai.com/auth": {
                "chatgpt_plan_type": "pro",
                "chatgpt_user_id": "user_123",
                "chatgpt_account_id": "acct_456"
            }
        }))
        .unwrap(),
    );
    format!("{header}.{payload}.sig")
}
