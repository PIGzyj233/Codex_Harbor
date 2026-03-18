use anyhow::{anyhow, Context, Result};
use std::time::Duration;

use crate::auth::AuthDotJson;

use super::models::{QuotaSnapshot, UsageResponse};

pub async fn fetch_quota(auth: &AuthDotJson, base_url: &str) -> Result<QuotaSnapshot> {
    let tokens = auth
        .tokens
        .as_ref()
        .ok_or_else(|| anyhow!("auth.json does not contain OAuth tokens"))?;
    let mut normalized = base_url.trim_end_matches('/').to_string();
    normalized.push_str("/wham/usage");

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .build()
        .context("failed to build quota HTTP client")?;
    let mut request = client
        .get(&normalized)
        .bearer_auth(&tokens.access_token)
        .header("Content-Type", "application/json");
    if let Some(account_id) = tokens
        .account_id
        .as_deref()
        .or(tokens.id_token.chatgpt_account_id.as_deref())
    {
        request = request.header("ChatGPT-Account-Id", account_id);
    }

    let response = request
        .send()
        .await
        .with_context(|| format!("failed to GET {normalized}"))?;
    let status = response.status();
    if status == reqwest::StatusCode::PAYMENT_REQUIRED {
        return Err(anyhow!(
            "No active subscription. Please renew your ChatGPT plan."
        ));
    }
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(anyhow!("GET {normalized} failed: {status}; body={body}"));
    }

    let payload: UsageResponse = response
        .json()
        .await
        .with_context(|| format!("failed to parse JSON from {normalized}"))?;

    let primary = payload
        .rate_limit
        .as_ref()
        .and_then(|rl| rl.primary_window.as_ref());
    let secondary = payload
        .rate_limit
        .as_ref()
        .and_then(|rl| rl.secondary_window.as_ref());

    Ok(QuotaSnapshot {
        primary_used_percent: primary.and_then(|w| w.used_percent).map(f64::from),
        primary_resets_at: primary.and_then(|w| w.reset_at),
        primary_window_seconds: primary.and_then(|w| w.limit_window_seconds),
        secondary_used_percent: secondary.and_then(|w| w.used_percent).map(f64::from),
        secondary_resets_at: secondary.and_then(|w| w.reset_at),
        secondary_window_seconds: secondary.and_then(|w| w.limit_window_seconds),
        credits_balance: payload.credits.as_ref().and_then(|c| c.balance.clone()),
        has_credits: payload.credits.as_ref().and_then(|c| c.has_credits),
        unlimited: payload.credits.as_ref().and_then(|c| c.unlimited),
        plan_type: payload
            .plan_type
            .or_else(|| tokens.id_token.chatgpt_plan_type.clone()),
    })
}
