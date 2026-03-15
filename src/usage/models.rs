use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct QuotaSnapshot {
    /// Primary window used percent (typically 5h).
    pub primary_used_percent: Option<f64>,
    /// Primary window reset unix timestamp.
    pub primary_resets_at: Option<i64>,
    /// Primary window duration in seconds.
    pub primary_window_seconds: Option<i32>,
    /// Secondary window used percent (typically weekly).
    pub secondary_used_percent: Option<f64>,
    /// Secondary window reset unix timestamp.
    pub secondary_resets_at: Option<i64>,
    /// Secondary window duration in seconds.
    pub secondary_window_seconds: Option<i32>,
    /// Credit balance string.
    pub credits_balance: Option<String>,
    pub has_credits: Option<bool>,
    pub unlimited: Option<bool>,
    pub plan_type: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct UsageResponse {
    pub(crate) plan_type: Option<String>,
    #[serde(default)]
    pub(crate) rate_limit: Option<UsageRateLimit>,
    #[serde(default)]
    pub(crate) credits: Option<UsageCredits>,
}

#[derive(Deserialize)]
pub(crate) struct UsageRateLimit {
    #[serde(default)]
    pub(crate) primary_window: Option<UsageWindow>,
    #[serde(default)]
    pub(crate) secondary_window: Option<UsageWindow>,
}

#[derive(Deserialize)]
pub(crate) struct UsageWindow {
    #[serde(default)]
    pub(crate) used_percent: Option<i32>,
    #[serde(default)]
    pub(crate) reset_at: Option<i64>,
    #[serde(default)]
    pub(crate) limit_window_seconds: Option<i32>,
    #[serde(default)]
    pub(crate) reset_after_seconds: Option<i32>,
}

#[derive(Deserialize)]
pub(crate) struct UsageCredits {
    #[serde(default)]
    pub(crate) balance: Option<String>,
    #[serde(default)]
    pub(crate) has_credits: Option<bool>,
    #[serde(default)]
    pub(crate) unlimited: Option<bool>,
}
