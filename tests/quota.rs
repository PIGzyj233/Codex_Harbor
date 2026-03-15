use base64::Engine;
use pretty_assertions::assert_eq;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use codex_login_manager::auth::{AuthDotJson, AuthMode, IdTokenInfo, TokenData};
use codex_login_manager::usage::{QuotaSnapshot, fetch_quota};

#[tokio::test]
async fn usage_client_calls_wham_usage() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/wham/usage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_usage_payload()))
        .mount(&server)
        .await;

    let snapshot = fetch_quota(&sample_auth(Some("acct_work")), &server.uri())
        .await
        .unwrap();
    assert_eq!(snapshot.plan_type.as_deref(), Some("pro"));
}

#[tokio::test]
async fn usage_client_sends_bearer_token_header() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/wham/usage"))
        .and(header("authorization", "Bearer access-work"))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_usage_payload()))
        .mount(&server)
        .await;

    fetch_quota(&sample_auth(Some("acct_work")), &server.uri())
        .await
        .unwrap();
}

#[tokio::test]
async fn usage_client_sends_chatgpt_account_id_header_when_available() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/wham/usage"))
        .and(header("chatgpt-account-id", "acct_work"))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_usage_payload()))
        .mount(&server)
        .await;

    fetch_quota(&sample_auth(Some("acct_work")), &server.uri())
        .await
        .unwrap();
}

#[tokio::test]
async fn missing_fields_map_to_optional_tui_values() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/wham/usage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "plan_type": "pro" })))
        .mount(&server)
        .await;

    let snapshot = fetch_quota(&sample_auth(None), &server.uri()).await.unwrap();
    assert_eq!(
        snapshot,
        QuotaSnapshot {
            primary_used_percent: None,
            primary_resets_at: None,
            primary_window_seconds: None,
            secondary_used_percent: None,
            secondary_resets_at: None,
            secondary_window_seconds: None,
            credits_balance: None,
            has_credits: None,
            unlimited: None,
            plan_type: Some("pro".to_string()),
        }
    );
}

fn sample_usage_payload() -> serde_json::Value {
    json!({
        "plan_type": "pro",
        "rate_limit": {
            "primary_window": {
                "used_percent": 42,
                "reset_at": 1234567890
            }
        },
        "credits": {
            "balance": "9.99",
            "has_credits": true,
            "unlimited": false
        }
    })
}

fn sample_auth(account_id: Option<&str>) -> AuthDotJson {
    AuthDotJson {
        auth_mode: Some(AuthMode::Chatgpt),
        openai_api_key: None,
        tokens: Some(TokenData {
            id_token: IdTokenInfo {
                email: Some("work@example.com".to_string()),
                chatgpt_plan_type: Some("pro".to_string()),
                chatgpt_user_id: Some("user_work".to_string()),
                chatgpt_account_id: account_id.map(ToOwned::to_owned),
                raw_jwt: sample_jwt(account_id),
            },
            access_token: "access-work".to_string(),
            refresh_token: "refresh-work".to_string(),
            account_id: account_id.map(ToOwned::to_owned),
        }),
        last_refresh: None,
    }
}

fn sample_jwt(account_id: Option<&str>) -> String {
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({
            "email": "work@example.com",
            "https://api.openai.com/auth": {
                "chatgpt_plan_type": "pro",
                "chatgpt_user_id": "user_work",
                "chatgpt_account_id": account_id
            }
        }))
        .unwrap(),
    );
    format!("{header}.{payload}.sig")
}
