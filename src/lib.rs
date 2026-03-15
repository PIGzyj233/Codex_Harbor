pub mod accounts;
pub mod app;
pub mod auth;
pub mod cli;
pub mod paths;
pub mod ui;
pub mod usage;

use anyhow::{Context, Result};
use std::path::Path;

pub async fn run(cli: cli::Cli) -> Result<()> {
    let codex_home = paths::resolve_codex_home(cli.codex_home)?;

    if let Some(profile_id) = cli.switch {
        accounts::use_profile(&codex_home, &profile_id).await?;
        if cli.launch {
            return launch_codex();
        }
        return Ok(());
    }

    let app = load_app(
        &codex_home,
        &default_quota_base_url(),
        &default_auth_base_url(),
        &default_client_id(),
    )?;
    let should_launch = app::run_app(app)?;
    if should_launch {
        return launch_codex();
    }
    Ok(())
}

pub fn load_app(
    codex_home: &Path,
    quota_base_url: &str,
    auth_base_url: &str,
    client_id: &str,
) -> Result<app::App> {
    let registry = accounts::ProfileRegistry::load(codex_home)?;
    Ok(app::App::with_environment(
        app::state::AppState::from_registry(registry),
        codex_home.to_path_buf(),
        quota_base_url.to_string(),
        auth_base_url.to_string(),
        client_id.to_string(),
    ))
}

fn launch_codex() -> Result<()> {
    use std::process::Command;
    let status = Command::new("codex")
        .status()
        .context("failed to launch codex — is it installed and on your PATH?")?;
    if !status.success() {
        anyhow::bail!("codex exited with {status}");
    }
    Ok(())
}

fn default_quota_base_url() -> String {
    std::env::var("CODEX_LOGIN_MANAGER_QUOTA_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://chatgpt.com/backend-api".to_string())
}

fn default_auth_base_url() -> String {
    std::env::var("CODEX_LOGIN_MANAGER_AUTH_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://auth.openai.com".to_string())
}

fn default_client_id() -> String {
    std::env::var("CODEX_LOGIN_MANAGER_CLIENT_ID")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "app_EMoamEEZ73f0CkXaXp7hrann".to_string())
}
