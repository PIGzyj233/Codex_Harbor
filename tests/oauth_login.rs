use base64::Engine;
use chrono::TimeZone;
use serde_json::json;
use url::Url;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use codex_login_manager::auth::{AuthMode, await_login_result, begin_login_session};

#[tokio::test]
async fn authorize_url_contains_pkce_and_redirect_uri() {
    let server = MockServer::start().await;
    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();

    assert!(session.auth_url.contains("code_challenge="));
    assert!(session.auth_url.contains("redirect_uri="));
    assert!(session.auth_url.contains("http%3A%2F%2Flocalhost%3A"));

    session.cancel_handle.cancel();
}

#[tokio::test]
async fn callback_rejects_wrong_state() {
    let server = MockServer::start().await;
    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();

    let response = reqwest::get(format!(
        "http://127.0.0.1:{}/auth/callback?code=test-code&state=wrong-state",
        session.callback_port
    ))
    .await
    .unwrap();

    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
    assert_eq!(response.text().await.unwrap(), "State mismatch");

    session.cancel_handle.cancel();
}

#[tokio::test]
async fn token_exchange_errors_surface_helpful_messages() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({"error":"invalid_grant","error_description":"expired code"})),
        )
        .mount(&server)
        .await;

    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();
    let callback_port = session.callback_port;
    let state = auth_query_value(&session.auth_url, "state");

    let wait = tokio::spawn(await_login_result(session));
    let response = reqwest::get(format!(
        "http://127.0.0.1:{callback_port}/auth/callback?code=test-code&state={state}"
    ))
    .await
    .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);

    let error = wait.await.unwrap().unwrap_err();
    assert!(error.to_string().contains("invalid_grant"));
    assert!(error.to_string().contains("expired code"));
}

#[tokio::test]
async fn callback_error_params_surface_provider_error() {
    let server = MockServer::start().await;
    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();
    let callback_port = session.callback_port;
    let state = auth_query_value(&session.auth_url, "state");

    let wait = tokio::spawn(await_login_result(session));
    let response = reqwest::get(format!(
        "http://127.0.0.1:{callback_port}/auth/callback?error=access_denied&error_description=user%20cancelled&state={state}"
    ))
    .await
    .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);

    let error = wait.await.unwrap().unwrap_err();
    assert!(error.to_string().contains("access_denied"));
    assert!(error.to_string().contains("user cancelled"));
}

#[tokio::test]
async fn successful_exchange_returns_auth_dot_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .and(body_string_contains("grant_type=authorization_code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id_token": sample_jwt(),
            "access_token": "access-token",
            "refresh_token": "refresh-token"
        })))
        .mount(&server)
        .await;

    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();
    let callback_port = session.callback_port;
    let state = auth_query_value(&session.auth_url, "state");

    let wait = tokio::spawn(await_login_result(session));
    let response = reqwest::get(format!(
        "http://127.0.0.1:{callback_port}/auth/callback?code=test-code&state={state}"
    ))
    .await
    .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);

    let auth = wait.await.unwrap().unwrap();
    assert_eq!(auth.auth_mode, Some(AuthMode::Chatgpt));
    assert_eq!(auth.tokens.as_ref().unwrap().access_token, "access-token");
    assert_eq!(auth.tokens.as_ref().unwrap().refresh_token, "refresh-token");
    assert_eq!(
        auth.tokens.as_ref().unwrap().account_id.as_deref(),
        Some("acct_456")
    );
    assert_eq!(
        auth.tokens
            .as_ref()
            .unwrap()
            .id_token
            .chatgpt_plan_type
            .as_deref(),
        Some("pro")
    );
    assert_eq!(
        auth.last_refresh,
        Some(chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap())
    );
}

#[tokio::test]
async fn dropping_session_releases_callback_port() {
    let server = MockServer::start().await;
    let callback_port = unused_local_port();
    let session = begin_login_session(sample_login_config_with_port(server.uri(), callback_port))
        .await
        .unwrap();
    drop(session);

    let replacement = wait_for_session_on_port(server.uri(), callback_port).await;
    replacement.cancel_handle.cancel();
}

#[tokio::test]
async fn invalid_auth_base_url_does_not_leak_callback_server() {
    let callback_port = unused_local_port();
    let error = begin_login_session(sample_login_config_with_port(
        "not a valid url".to_string(),
        callback_port,
    ))
    .await
    .err()
    .unwrap();
    assert!(error.to_string().contains("invalid auth base URL"));

    let server = MockServer::start().await;
    let replacement = begin_login_session(sample_login_config_with_port(server.uri(), callback_port))
        .await
        .unwrap();
    replacement.cancel_handle.cancel();
}

#[tokio::test]
async fn cancel_during_token_exchange_interrupts_login() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(std::time::Duration::from_secs(5))
                .set_body_json(json!({
                    "id_token": sample_jwt(),
                    "access_token": "access-token",
                    "refresh_token": "refresh-token"
                })),
        )
        .mount(&server)
        .await;

    let session = begin_login_session(sample_login_config(server.uri()))
        .await
        .unwrap();
    let callback_port = session.callback_port;
    let state = auth_query_value(&session.auth_url, "state");
    let cancel_handle = session.cancel_handle.clone();

    let wait = tokio::spawn(await_login_result(session));
    let callback = tokio::spawn(async move {
        reqwest::get(format!(
            "http://127.0.0.1:{callback_port}/auth/callback?code=test-code&state={state}"
        ))
        .await
        .unwrap()
        .status()
    });

    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    cancel_handle.cancel();

    let result = tokio::time::timeout(std::time::Duration::from_secs(1), wait)
        .await
        .expect("login should cancel promptly")
        .unwrap()
        .unwrap_err();
    assert!(result.to_string().contains("login cancelled"));

    let status = callback.await.unwrap();
    assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
}

fn sample_login_config(auth_base_url: String) -> codex_login_manager::auth::LoginConfig {
    sample_login_config_with_port(auth_base_url, 0)
}

fn sample_login_config_with_port(
    auth_base_url: String,
    callback_port: u16,
) -> codex_login_manager::auth::LoginConfig {
    codex_login_manager::auth::LoginConfig {
        auth_base_url,
        client_id: "client-id".to_string(),
        callback_port,
        open_browser: false,
        clock: std::sync::Arc::new(|| {
            chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap()
        }),
    }
}

fn auth_query_value(auth_url: &str, key: &str) -> String {
    Url::parse(auth_url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, value)| value.into_owned())
        .unwrap()
}

fn unused_local_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn wait_for_session_on_port(
    auth_base_url: String,
    callback_port: u16,
) -> codex_login_manager::auth::LoginSession {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match begin_login_session(sample_login_config_with_port(
            auth_base_url.clone(),
            callback_port,
        ))
        .await
        {
            Ok(session) => return session,
            Err(error)
                if (error.to_string().contains("10048")
                    || error.to_string().contains("already in use"))
                    && std::time::Instant::now() < deadline =>
            {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
            Err(error) => panic!("expected callback port to be released, got {error}"),
        }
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
