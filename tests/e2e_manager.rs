use base64::Engine;
use chrono::TimeZone;
use serde_json::json;
use std::thread;
use std::time::Duration;
use tempfile::tempdir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use codex_login_manager::accounts::finalize_added_profile;
use codex_login_manager::app::events::Action;
use codex_login_manager::auth::{AuthDotJson, AuthMode, IdTokenInfo, TokenData};
use codex_login_manager::load_app;

#[test]
fn switching_profiles_updates_target_auth_and_reads_quota() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let temp = tempdir().unwrap();
    runtime.block_on(async {
        finalize_added_profile(temp.path(), "work", sample_auth("work"))
            .await
            .unwrap();
        finalize_added_profile(temp.path(), "personal", sample_auth("personal"))
            .await
            .unwrap();
    });

    let server = runtime.block_on(MockServer::start());
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/wham/usage"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "plan_type": "pro",
                "rate_limit": { "primary_window": { "used_percent": 18, "reset_at": 1234567890 } },
                "credits": { "balance": "15.00", "has_credits": true, "unlimited": false }
            })))
            .mount(&server)
            .await;
    });

    let mut app = load_app(
        temp.path(),
        &server.uri(),
        "https://auth.openai.com",
        "test-client-id",
    )
    .unwrap();
    assert!(app.state.select_profile_id("personal"));

    app.handle_action(Action::SwitchSelected).unwrap();
    let auth = std::fs::read_to_string(temp.path().join("auth.json")).unwrap();
    assert!(auth.contains("personal"));

    app.execute_command_str("/quota").unwrap();
    wait_for_quota_refresh(&mut app);
    assert_eq!(
        app.state
            .quota_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.plan_type.as_deref()),
        Some("pro")
    );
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
    let header =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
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

fn wait_for_quota_refresh(app: &mut codex_login_manager::app::App) {
    for _ in 0..100 {
        app.tick().unwrap();
        if !app.state.quota_loading {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("quota refresh did not finish in time");
}
