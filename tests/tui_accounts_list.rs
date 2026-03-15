use chrono::TimeZone;

use codex_login_manager::accounts::{ProfileRecord, ProfileRegistry};
use codex_login_manager::app::state::AppState;
use codex_login_manager::ui::accounts_list::render_accounts_list;

#[test]
fn accounts_list_renders_active_profile_marker() {
    let output = render_accounts_list(&sample_app_state());
    assert!(output.contains("[●] work"));
}

fn sample_app_state() -> AppState {
    let mut registry = ProfileRegistry::default();
    registry.profiles = vec![
        ProfileRecord {
            id: "work".to_string(),
            label: "Work".to_string(),
            email: Some("work@example.com".to_string()),
            account_id: Some("acct_work".to_string()),
            plan_type: Some("pro".to_string()),
            created_at: chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap(),
            last_used_at: None,
        },
        ProfileRecord {
            id: "personal".to_string(),
            label: "Personal".to_string(),
            email: Some("personal@example.com".to_string()),
            account_id: Some("acct_personal".to_string()),
            plan_type: Some("plus".to_string()),
            created_at: chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap(),
            last_used_at: None,
        },
    ];
    registry.active_profile = Some("work".to_string());

    AppState::from_registry(registry)
}
