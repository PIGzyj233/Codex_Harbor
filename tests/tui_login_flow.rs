use chrono::TimeZone;

use codex_login_manager::accounts::{ProfileRecord, ProfileRegistry};
use codex_login_manager::app::events::{Action, AppEvent};
use codex_login_manager::app::state::{AppMode, AppState, LoginState};
use codex_login_manager::app::App;
use codex_login_manager::ui::login_modal::render_login_progress;

#[test]
fn add_command_enters_login_modal_state() {
    let mut app = sample_app();
    app.execute_command_str("/add").unwrap();

    assert!(matches!(app.state.mode, AppMode::Login(LoginState::Starting)));
}

#[test]
fn login_progress_view_shows_browser_instruction() {
    let output = render_login_progress(&sample_login_state());
    assert!(output.contains("Open this link in your browser"));
}

#[test]
fn successful_background_result_returns_to_list_and_highlights_new_account() {
    let mut app = sample_app();
    app.execute_command_str("/add").unwrap();
    app.handle_event(AppEvent::LoginStarted {
        auth_url: "https://auth.example.com".to_string(),
        cancel_handle: None,
    })
    .unwrap();
    app.state.registry.profiles.push(ProfileRecord {
        id: "personal".to_string(),
        label: "Personal".to_string(),
        email: Some("personal@example.com".to_string()),
        account_id: Some("acct_personal".to_string()),
        plan_type: Some("plus".to_string()),
        created_at: chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap(),
        last_used_at: None,
    });

    app.handle_event(AppEvent::LoginSucceeded {
        profile_id: "personal".to_string(),
    })
    .unwrap();

    assert!(matches!(app.state.mode, AppMode::Main));
    assert_eq!(app.state.selected_profile().map(|profile| profile.id.as_str()), Some("personal"));
}

#[test]
fn canceled_login_returns_cleanly_to_list() {
    let mut app = sample_app();
    app.execute_command_str("/add").unwrap();

    app.handle_action(Action::Cancel).unwrap();

    assert!(matches!(app.state.mode, AppMode::Main));
}

fn sample_app() -> App {
    App::new(AppState::from_registry(sample_registry()))
}

fn sample_login_state() -> LoginState {
    LoginState::WaitingForBrowser {
        auth_url: "https://auth.example.com".to_string(),
    }
}

fn sample_registry() -> ProfileRegistry {
    ProfileRegistry {
        version: 1,
        active_profile: Some("work".to_string()),
        profiles: vec![ProfileRecord {
            id: "work".to_string(),
            label: "Work".to_string(),
            email: Some("work@example.com".to_string()),
            account_id: Some("acct_work".to_string()),
            plan_type: Some("pro".to_string()),
            created_at: chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap(),
            last_used_at: None,
        }],
    }
}
