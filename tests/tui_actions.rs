use base64::Engine;
use chrono::TimeZone;
use serde_json::json;
use std::thread;
use std::time::Duration;
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use codex_login_manager::accounts::finalize_added_profile;
use codex_login_manager::app::events::Action;
use codex_login_manager::app::state::AppState;
use codex_login_manager::app::App;
use codex_login_manager::auth::{AuthDotJson, AuthMode, IdTokenInfo, TokenData};

#[test]
fn switch_action_marks_profile_active_after_success() {
    let env = setup_app_env();
    let mut app = env.app();
    assert!(app.state.select_profile_id("work"));

    app.handle_action(Action::SwitchSelected).unwrap();

    assert_eq!(app.active_profile_id(), Some("work"));
}

#[test]
fn remove_command_deletes_selected_profile_and_keeps_selection_valid() {
    let env = setup_app_env();
    let mut app = env.app();
    assert!(app.state.select_profile_id("work"));

    app.execute_command_str("/delete").unwrap();
    app.handle_action(Action::Confirm).unwrap();

    assert_eq!(app.state.registry.profiles.len(), 1);
    assert_eq!(
        app.state
            .selected_profile()
            .map(|profile| profile.id.as_str()),
        Some("personal")
    );
}

#[test]
fn quota_refresh_populates_snapshot() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(MockServer::start());
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/wham/usage"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "plan_type": "pro",
                "rate_limit": { "primary_window": { "used_percent": 42, "reset_at": 1234567890 } },
                "credits": { "balance": "9.99", "has_credits": true, "unlimited": false }
            })))
            .mount(&server)
            .await;
    });

    let env = setup_app_env_with_quota(server.uri());
    let mut app = env.app();

    app.execute_command_str("/quota").unwrap();
    wait_for_quota_refresh(&mut app);

    let snapshot = app
        .state
        .quota_snapshot
        .as_ref()
        .expect("quota should be loaded");
    assert_eq!(snapshot.primary_used_percent, Some(42.0));
    assert_eq!(snapshot.credits_balance.as_deref(), Some("9.99"));
}

#[test]
fn launch_command_switches_and_requests_launch() {
    let env = setup_app_env();
    let mut app = env.app();
    assert!(app.state.select_profile_id("work"));

    app.execute_command_str("/launch").unwrap();

    assert_eq!(app.active_profile_id(), Some("work"));
    assert!(app.launch_requested());
    assert!(app.should_quit());
}

#[test]
fn quota_failure_shows_non_blocking_error() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(MockServer::start());
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/wham/usage"))
            .respond_with(ResponseTemplate::new(500).set_body_string("backend exploded"))
            .mount(&server)
            .await;
    });

    let env = setup_app_env_with_quota(server.uri());
    let mut app = env.app();

    app.execute_command_str("/quota").unwrap();
    wait_for_quota_refresh(&mut app);

    assert!(app.state.quota_error.is_some());
}

#[test]
fn quota_refresh_enters_loading_state_before_result_arrives() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(MockServer::start());
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/wham/usage"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_millis(100))
                    .set_body_json(json!({
                        "plan_type": "pro",
                        "rate_limit": { "primary_window": { "used_percent": 42, "reset_at": 1234567890 } }
                    })),
            )
            .mount(&server)
            .await;
    });

    let env = setup_app_env_with_quota(server.uri());
    let mut app = env.app();

    app.execute_command_str("/quota").unwrap();

    assert!(app.state.quota_loading);
    assert!(app.state.quota_snapshot.is_none());

    wait_for_quota_refresh(&mut app);
    assert!(!app.state.quota_loading);
    assert!(app.state.quota_snapshot.is_some());
}

struct AppEnv {
    temp: TempDir,
    quota_base_url: String,
}

impl AppEnv {
    fn app(&self) -> App {
        let registry =
            codex_login_manager::accounts::ProfileRegistry::load(self.temp.path()).unwrap();
        let mut app = App::with_environment(
            AppState::from_registry(registry),
            self.temp.path().to_path_buf(),
            self.quota_base_url.clone(),
            "https://auth.openai.com".to_string(),
            "test-client-id".to_string(),
        );
        app.state.selected_index = 0;
        app
    }
}

fn setup_app_env() -> AppEnv {
    setup_app_env_with_quota("http://127.0.0.1:9".to_string())
}

fn setup_app_env_with_quota(quota_base_url: String) -> AppEnv {
    let temp = tempfile::tempdir().unwrap();
    run_async(finalize_added_profile(
        temp.path(),
        "work",
        sample_auth("work"),
    ))
    .unwrap();
    run_async(finalize_added_profile(
        temp.path(),
        "personal",
        sample_auth("personal"),
    ))
    .unwrap();
    AppEnv {
        temp,
        quota_base_url,
    }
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

fn wait_for_quota_refresh(app: &mut App) {
    for _ in 0..100 {
        app.tick().unwrap();
        if !app.state.quota_loading {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("quota refresh did not finish in time");
}

fn run_async<F, T>(future: F) -> anyhow::Result<T>
where
    F: std::future::Future<Output = anyhow::Result<T>>,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(future)
}
