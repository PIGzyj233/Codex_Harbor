use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use reqwest::StatusCode;
use serde::Deserialize;
use url::Url;

use super::auth_json::{AuthDotJson, AuthMode};
use super::login_server::{CallbackServerConfig, LoginCancelHandle, spawn_callback_server};
use super::pkce::{PkceCodes, generate_pkce, generate_state};
use super::{TokenData, parse_chatgpt_jwt_claims};

pub struct LoginConfig {
    pub auth_base_url: String,
    pub client_id: String,
    pub callback_port: u16,
    pub open_browser: bool,
    pub clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
}

pub struct LoginSession {
    pub auth_url: String,
    pub callback_port: u16,
    pub cancel_handle: LoginCancelHandle,
    result_rx: Option<tokio::sync::oneshot::Receiver<Result<AuthDotJson>>>,
}

impl Drop for LoginSession {
    fn drop(&mut self) {
        self.cancel_handle.cancel();
    }
}

pub async fn begin_login_session(config: LoginConfig) -> Result<LoginSession> {
    validate_auth_base_url(&config.auth_base_url)?;
    let pkce = generate_pkce();
    let state = generate_state();
    let started = spawn_callback_server(CallbackServerConfig {
        auth_base_url: config.auth_base_url.clone(),
        client_id: config.client_id.clone(),
        callback_port: config.callback_port,
        expected_state: state.clone(),
        pkce: pkce.clone(),
        clock: config.clock.clone(),
    })?;

    let redirect_uri = format!("http://localhost:{}/auth/callback", started.callback_port);
    let auth_url = build_authorize_url(
        &config.auth_base_url,
        &config.client_id,
        &redirect_uri,
        &pkce,
        &state,
    )?;

    if config.open_browser {
        let _ = webbrowser::open(&auth_url);
    }

    Ok(LoginSession {
        auth_url,
        callback_port: started.callback_port,
        cancel_handle: started.cancel_handle,
        result_rx: Some(started.result_rx),
    })
}

pub async fn await_login_result(mut session: LoginSession) -> Result<AuthDotJson> {
    let result_rx = session
        .result_rx
        .take()
        .ok_or_else(|| anyhow!("login result already awaited"))?;
    result_rx
        .await
        .map_err(|_| anyhow!("login session ended unexpectedly"))?
}

pub(crate) async fn exchange_code_for_tokens(
    auth_base_url: &str,
    client_id: &str,
    redirect_uri: &str,
    pkce: &PkceCodes,
    code: &str,
) -> Result<AuthDotJson> {
    let base_url = auth_base_url.trim_end_matches('/');
    let request_body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("client_id", client_id)
        .append_pair("code_verifier", &pkce.code_verifier)
        .finish();
    let response = reqwest::Client::new()
        .post(format!("{base_url}/oauth/token"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(request_body)
        .send()
        .await
        .context("failed to exchange authorization code")?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(token_exchange_error(status, &body));
    }

    let payload: TokenResponse = response
        .json()
        .await
        .context("failed to parse token response")?;
    auth_from_tokens(payload)
}

pub(crate) fn auth_with_timestamp(auth: AuthDotJson, now: DateTime<Utc>) -> AuthDotJson {
    AuthDotJson {
        last_refresh: Some(now),
        ..auth
    }
}

fn build_authorize_url(
    auth_base_url: &str,
    client_id: &str,
    redirect_uri: &str,
    pkce: &PkceCodes,
    state: &str,
) -> Result<String> {
    // Validate the base URL.
    authorize_endpoint(auth_base_url)?;

    // Build query string with urlencoding::encode (percent-encodes spaces as
    // %20) to match the official codex CLI. Using url::Url::query_pairs_mut
    // would encode spaces as '+' which the OpenAI auth server rejects.
    let query = [
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        (
            "scope",
            "openid profile email offline_access api.connectors.read api.connectors.invoke",
        ),
        ("code_challenge", &pkce.code_challenge),
        ("code_challenge_method", "S256"),
        ("id_token_add_organizations", "true"),
        ("codex_cli_simplified_flow", "true"),
        ("state", state),
        ("originator", "codex_cli_rs"),
    ];
    let qs = query
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let base_url = auth_base_url.trim_end_matches('/');
    Ok(format!("{base_url}/oauth/authorize?{qs}"))
}

fn validate_auth_base_url(auth_base_url: &str) -> Result<()> {
    authorize_endpoint(auth_base_url).map(|_| ())
}

fn authorize_endpoint(auth_base_url: &str) -> Result<Url> {
    let base_url = auth_base_url.trim_end_matches('/');
    Url::parse(&format!("{base_url}/oauth/authorize"))
        .with_context(|| format!("invalid auth base URL {auth_base_url}"))
}

fn auth_from_tokens(tokens: TokenResponse) -> Result<AuthDotJson> {
    let id_token = parse_chatgpt_jwt_claims(&tokens.id_token)?;
    let account_id = id_token.chatgpt_account_id.clone();

    Ok(AuthDotJson {
        auth_mode: Some(AuthMode::Chatgpt),
        openai_api_key: None,
        tokens: Some(TokenData {
            id_token,
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            account_id,
        }),
        last_refresh: None,
    })
}

fn token_exchange_error(status: StatusCode, body: &str) -> anyhow::Error {
    #[derive(Deserialize)]
    struct ErrorBody {
        error: Option<String>,
        error_description: Option<String>,
    }

    match serde_json::from_str::<ErrorBody>(body) {
        Ok(parsed) => anyhow!(
            "token endpoint returned status {status}: {}{}",
            parsed.error.unwrap_or_else(|| "unknown_error".to_string()),
            parsed
                .error_description
                .map(|description| format!(" ({description})"))
                .unwrap_or_default()
        ),
        Err(_) => anyhow!("token endpoint returned status {status}: {body}"),
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
    access_token: String,
    refresh_token: String,
}
