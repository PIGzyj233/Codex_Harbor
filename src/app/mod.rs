pub mod events;
pub mod state;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{execute, terminal};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use self::events::{parse_command, tab_complete, Action, AppEvent, Command};
use self::state::{AppMode, AppState, ConfirmRemoveState, LoginState};
use crate::accounts::{finalize_added_profile, remove_profile, use_profile, ProfileRegistry};
use crate::auth::{await_login_result, begin_login_session, LoginCancelHandle, LoginConfig};
use crate::paths::profile_auth_file;
use crate::ui;
use crate::usage::fetch_quota;

pub struct App {
    pub state: AppState,
    codex_home: Option<PathBuf>,
    quota_base_url: Option<String>,
    auth_base_url: Option<String>,
    client_id: Option<String>,
    pending_login_cancel: Option<LoginCancelHandle>,
    login_event_rx: Option<mpsc::Receiver<AppEvent>>,
    quota_event_rx: Option<mpsc::Receiver<AppEvent>>,
    should_quit: bool,
    launch_requested: bool,
}

impl App {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            codex_home: None,
            quota_base_url: None,
            auth_base_url: None,
            client_id: None,
            pending_login_cancel: None,
            login_event_rx: None,
            quota_event_rx: None,
            should_quit: false,
            launch_requested: false,
        }
    }

    pub fn with_environment(
        state: AppState,
        codex_home: impl Into<PathBuf>,
        quota_base_url: impl Into<String>,
        auth_base_url: impl Into<String>,
        client_id: impl Into<String>,
    ) -> Self {
        Self {
            state,
            codex_home: Some(codex_home.into()),
            quota_base_url: Some(quota_base_url.into()),
            auth_base_url: Some(auth_base_url.into()),
            client_id: Some(client_id.into()),
            pending_login_cancel: None,
            login_event_rx: None,
            quota_event_rx: None,
            should_quit: false,
            launch_requested: false,
        }
    }

    pub fn handle_action(&mut self, action: Action) -> Result<()> {
        match action {
            Action::MoveUp => self.state.move_selection(-1),
            Action::MoveDown => self.state.move_selection(1),
            Action::SwitchSelected => self.switch_selected_profile()?,
            Action::Confirm => self.confirm_current_mode()?,
            Action::Cancel => {
                if !self.state.input_is_empty() {
                    self.state.input_clear();
                } else {
                    self.cancel_login();
                }
            }
            Action::None => {}
        }
        Ok(())
    }

    pub fn handle_key_event(&mut self, key_event: KeyEvent) -> Result<()> {
        match self.state.mode.clone() {
            AppMode::CommandMenu { selection } => {
                self.handle_key_in_command_menu(key_event, selection)?;
            }
            AppMode::Main => {
                self.handle_key_in_main(key_event)?;
            }
            AppMode::Login(_) => {
                self.handle_key_in_modal(key_event)?;
            }
            AppMode::ConfirmRemove(_) => {
                self.handle_key_in_modal(key_event)?;
            }
        }
        Ok(())
    }

    fn handle_key_in_command_menu(&mut self, key_event: KeyEvent, selection: usize) -> Result<()> {
        use crate::app::events::filtered_commands;

        match key_event.code {
            KeyCode::Esc => {
                self.state.input_clear();
                self.state.mode = AppMode::Main;
            }
            KeyCode::Enter => {
                let matches = filtered_commands(&self.state.input_buffer);
                if !matches.is_empty() {
                    let (name, _) = matches[selection.min(matches.len() - 1)];
                    let name = name.to_string();
                    self.state.input_clear();
                    self.state.mode = AppMode::Main;
                    self.execute_command_str(&name)?;
                }
                // empty list: no-op
            }
            KeyCode::Up => {
                let matches = filtered_commands(&self.state.input_buffer);
                if !matches.is_empty() {
                    let new_sel = if selection == 0 {
                        matches.len() - 1
                    } else {
                        selection - 1
                    };
                    self.state.mode = AppMode::CommandMenu { selection: new_sel };
                }
            }
            KeyCode::Down => {
                let matches = filtered_commands(&self.state.input_buffer);
                if !matches.is_empty() {
                    let new_sel = (selection + 1) % matches.len();
                    self.state.mode = AppMode::CommandMenu { selection: new_sel };
                }
            }
            KeyCode::Backspace => {
                self.state.input_backspace();
                if self.state.input_is_empty() {
                    self.state.mode = AppMode::Main;
                } else {
                    // selection resets to 0 on every filter change
                    self.state.mode = AppMode::CommandMenu { selection: 0 };
                }
            }
            KeyCode::Char(ch) => {
                self.state.input_insert(ch);
                // selection resets to 0 on every filter change
                self.state.mode = AppMode::CommandMenu { selection: 0 };
            }
            // Left, Right, Tab: no-op
            _ => {}
        }
        Ok(())
    }

    fn handle_key_in_main(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc => {
                self.handle_action(Action::Cancel)?;
            }
            KeyCode::Enter => {
                if self.state.input_is_empty() {
                    self.handle_action(Action::SwitchSelected)?;
                } else {
                    let input = self.state.input_buffer.clone();
                    self.state.input_clear();
                    self.execute_command_str(&input)?;
                }
            }
            KeyCode::Tab => {
                if !self.state.input_is_empty() {
                    if let Some(completed) = tab_complete(&self.state.input_buffer) {
                        self.state.input_buffer = completed.to_string();
                        self.state.input_cursor = self.state.input_buffer.len();
                    }
                }
            }
            KeyCode::Up => {
                if self.state.input_is_empty() {
                    self.handle_action(Action::MoveUp)?;
                }
            }
            KeyCode::Down => {
                if self.state.input_is_empty() {
                    self.handle_action(Action::MoveDown)?;
                }
            }
            KeyCode::Left => {
                if !self.state.input_is_empty() {
                    self.state.input_move_left();
                }
            }
            KeyCode::Right => {
                if !self.state.input_is_empty() {
                    self.state.input_move_right();
                }
            }
            KeyCode::Backspace => {
                self.state.input_backspace();
            }
            KeyCode::Char('/') if self.state.input_is_empty() => {
                self.state.input_insert('/');
                self.state.mode = AppMode::CommandMenu { selection: 0 };
            }
            KeyCode::Char(ch) => {
                self.state.input_insert(ch);
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_key_in_modal(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc => {
                self.handle_action(Action::Cancel)?;
            }
            KeyCode::Enter => {
                self.handle_action(Action::Confirm)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn execute_command_str(&mut self, input: &str) -> Result<()> {
        match parse_command(input) {
            Some(cmd) => self.execute_command(cmd),
            None => {
                self.state.status_message = Some(format!(
                    "Unknown command: {input}. Type /help for available commands."
                ));
                Ok(())
            }
        }
    }

    fn execute_command(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::Add => {
                self.state.mode = AppMode::Login(LoginState::Starting);
                self.state.status_message = Some("Starting browser login...".to_string());
            }
            Command::Delete => self.begin_remove_selected(),
            Command::Launch => {
                self.switch_selected_profile()?;
                self.launch_requested = true;
                self.should_quit = true;
            }
            Command::LaunchNext => self.launch_next_available()?,
            Command::Quota => self.refresh_quota_for_selected()?,
            Command::Quit => self.should_quit = true,
            Command::Retry => self.retry_current_mode()?,
            Command::Help => {
                self.state.status_message = Some(
                    "Commands: /add /delete /launch /launch-next /quota /retry /quit /help"
                        .to_string(),
                );
            }
        }
        Ok(())
    }

    fn launch_next_available(&mut self) -> Result<()> {
        let len = self.state.registry.profiles.len();
        if len == 0 {
            self.state.status_message = Some("No profiles. Use /add to add one.".to_string());
            return Ok(());
        }

        let idx = (self.state.selected_index + 1) % len;
        self.state.selected_index = idx;
        self.switch_selected_profile()?;
        self.launch_requested = true;
        self.should_quit = true;
        Ok(())
    }

    pub fn handle_event(&mut self, event: AppEvent) -> Result<()> {
        match event {
            AppEvent::LoginStarted {
                auth_url,
                cancel_handle,
            } => {
                self.pending_login_cancel = cancel_handle;
                self.state.mode = AppMode::Login(LoginState::WaitingForBrowser { auth_url });
                self.state.status_message = Some("Finish login in your browser".to_string());
            }
            AppEvent::LoginSucceeded { profile_id } => {
                self.clear_login_background_state();
                if let Some(codex_home) = self.codex_home.as_deref() {
                    if let Ok(registry) = ProfileRegistry::load(codex_home) {
                        self.state.registry = registry;
                    }
                }
                self.state.mode = AppMode::Main;
                self.state.select_profile_id(&profile_id);
                self.state.status_message = Some(format!("Added profile {profile_id}"));
            }
            AppEvent::LoginFailed { message } => {
                self.clear_login_background_state();
                self.state.mode = AppMode::Login(LoginState::Failed {
                    message: message.clone(),
                });
                self.state.status_message = Some(message);
            }
            AppEvent::QuotaLoaded { snapshot } => {
                self.clear_quota_background_state();
                self.state.quota_snapshot = Some(snapshot);
                self.state.quota_error = None;
                self.state.status_message = Some("Quota refreshed".to_string());
            }
            AppEvent::QuotaFailed { message } => {
                self.clear_quota_background_state();
                self.state.quota_snapshot = None;
                self.state.quota_error = Some(message.clone());
                self.state.status_message = Some(message);
            }
            AppEvent::CancelLogin => self.cancel_login(),
        }

        Ok(())
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn launch_requested(&self) -> bool {
        self.launch_requested
    }

    pub fn active_profile_id(&self) -> Option<&str> {
        self.state.active_profile_id()
    }

    fn cancel_login(&mut self) {
        if let Some(cancel_handle) = self.pending_login_cancel.take() {
            cancel_handle.cancel();
        }
        self.login_event_rx = None;
        self.state.mode = AppMode::Main;
        self.state.status_message = Some("Login canceled".to_string());
    }

    fn clear_login_background_state(&mut self) {
        self.pending_login_cancel = None;
        self.login_event_rx = None;
    }

    fn clear_quota_background_state(&mut self) {
        self.quota_event_rx = None;
        self.state.quota_loading = false;
    }

    fn switch_selected_profile(&mut self) -> Result<()> {
        let profile_id = match self.state.selected_profile_id().map(ToOwned::to_owned) {
            Some(id) => id,
            None => {
                self.state.status_message =
                    Some("No profile selected — use /add to add one".to_string());
                return Ok(());
            }
        };
        let codex_home = self.codex_home.as_deref().context("missing CODEX_HOME")?;

        run_async(use_profile(codex_home, &profile_id))?;
        self.state.registry = ProfileRegistry::load(codex_home)?;
        self.state.select_profile_id(&profile_id);
        self.state.status_message = Some(format!("Switched to {profile_id}"));
        Ok(())
    }

    fn begin_remove_selected(&mut self) {
        if let Some(profile) = self.state.selected_profile() {
            self.state.mode = AppMode::ConfirmRemove(ConfirmRemoveState {
                profile_id: profile.id.clone(),
                label: profile.label.clone(),
            });
        }
    }

    fn confirm_current_mode(&mut self) -> Result<()> {
        match &self.state.mode {
            AppMode::ConfirmRemove(confirm) => {
                let codex_home = self.codex_home.as_deref().context("missing CODEX_HOME")?;
                let profile_id = confirm.profile_id.clone();
                run_async(remove_profile(codex_home, &profile_id))?;
                self.state.registry = ProfileRegistry::load(codex_home)?;
                self.state.mode = AppMode::Main;
                self.state.clamp_selection();
                self.state.status_message = Some(format!("Removed {profile_id}"));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn refresh_quota_for_selected(&mut self) -> Result<()> {
        if self.state.quota_loading {
            self.state.status_message = Some("Quota refresh already in progress...".to_string());
            return Ok(());
        }

        let profile_id = match self.state.selected_profile_id().map(ToOwned::to_owned) {
            Some(id) => id,
            None => {
                self.state.status_message =
                    Some("No profile selected — use /add to add one".to_string());
                return Ok(());
            }
        };
        let codex_home = self.codex_home.as_deref().context("missing CODEX_HOME")?;
        let quota_base_url = self
            .quota_base_url
            .clone()
            .context("missing quota base URL")?;
        let auth = read_profile_auth(codex_home, &profile_id)?;

        self.state.quota_loading = true;
        self.state.quota_error = None;
        self.state.status_message = Some("Refreshing quota".to_string());

        let (tx, rx) = mpsc::channel();
        self.quota_event_rx = Some(rx);

        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(error) => {
                    let _ = tx.send(AppEvent::QuotaFailed {
                        message: format!("failed to start runtime: {error}"),
                    });
                    return;
                }
            };

            let event = runtime.block_on(async move {
                match fetch_quota(&auth, &quota_base_url).await {
                    Ok(snapshot) => AppEvent::QuotaLoaded { snapshot },
                    Err(error) => AppEvent::QuotaFailed {
                        message: error.to_string(),
                    },
                }
            });

            let _ = tx.send(event);
        });

        Ok(())
    }

    fn retry_current_mode(&mut self) -> Result<()> {
        if self.state.quota_error.is_some() {
            self.refresh_quota_for_selected()?;
        } else if matches!(self.state.mode, AppMode::Login(LoginState::Failed { .. })) {
            self.state.mode = AppMode::Login(LoginState::Starting);
            self.state.status_message = Some("Retrying login...".to_string());
        }
        Ok(())
    }

    fn spawn_login_flow(&mut self) {
        let auth_base_url = match self.auth_base_url.clone() {
            Some(url) => url,
            None => {
                self.state.mode = AppMode::Login(LoginState::Failed {
                    message: "auth base URL not configured".to_string(),
                });
                self.state.status_message = Some("auth base URL not configured".to_string());
                return;
            }
        };
        let client_id = match self.client_id.clone() {
            Some(id) => id,
            None => {
                self.state.mode = AppMode::Login(LoginState::Failed {
                    message: "client ID not configured".to_string(),
                });
                self.state.status_message = Some("client ID not configured".to_string());
                return;
            }
        };
        let codex_home = match self.codex_home.clone() {
            Some(home) => home,
            None => {
                self.state.mode = AppMode::Login(LoginState::Failed {
                    message: "CODEX_HOME not configured".to_string(),
                });
                self.state.status_message = Some("CODEX_HOME not configured".to_string());
                return;
            }
        };

        let (tx, rx) = mpsc::channel();
        self.login_event_rx = Some(rx);

        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(error) => {
                    let _ = tx.send(AppEvent::LoginFailed {
                        message: format!("failed to start runtime: {error}"),
                    });
                    return;
                }
            };

            runtime.block_on(async move {
                let config = LoginConfig {
                    auth_base_url,
                    client_id,
                    callback_port: 1455,
                    open_browser: true,
                    clock: std::sync::Arc::new(chrono::Utc::now),
                };

                let session = match begin_login_session(config).await {
                    Ok(session) => session,
                    Err(error) => {
                        let _ = tx.send(AppEvent::LoginFailed {
                            message: error.to_string(),
                        });
                        return;
                    }
                };

                let cancel_handle = session.cancel_handle.clone();
                let _ = tx.send(AppEvent::LoginStarted {
                    auth_url: session.auth_url.clone(),
                    cancel_handle: Some(cancel_handle),
                });

                let auth = match await_login_result(session).await {
                    Ok(auth) => auth,
                    Err(error) => {
                        let _ = tx.send(AppEvent::LoginFailed {
                            message: error.to_string(),
                        });
                        return;
                    }
                };

                let profile_id = auth
                    .tokens
                    .as_ref()
                    .and_then(|t| t.id_token.email.as_deref())
                    .unwrap_or("profile");
                let profile_id = crate::accounts::ProfileRegistry::sanitize_profile_id(profile_id);

                if let Err(error) = finalize_added_profile(&codex_home, &profile_id, auth).await {
                    let _ = tx.send(AppEvent::LoginFailed {
                        message: error.to_string(),
                    });
                    return;
                }

                let _ = tx.send(AppEvent::LoginSucceeded { profile_id });
            });
        });
    }

    fn maybe_spawn_login(&mut self) {
        if !matches!(self.state.mode, AppMode::Login(LoginState::Starting)) {
            return;
        }
        if self.login_event_rx.is_some() {
            return;
        }
        self.spawn_login_flow();
    }

    fn drain_events(&mut self) -> Result<()> {
        let (login_events, login_disconnected) = drain_receiver(&mut self.login_event_rx);
        let login_had_events = !login_events.is_empty();
        for event in login_events {
            self.handle_event(event)?;
        }
        if login_disconnected && !login_had_events && matches!(self.state.mode, AppMode::Login(_)) {
            self.handle_event(AppEvent::LoginFailed {
                message: "Login task ended unexpectedly".to_string(),
            })?;
        }

        let (quota_events, quota_disconnected) = drain_receiver(&mut self.quota_event_rx);
        let quota_had_events = !quota_events.is_empty();
        for event in quota_events {
            self.handle_event(event)?;
        }
        if quota_disconnected && !quota_had_events && self.state.quota_loading {
            self.handle_event(AppEvent::QuotaFailed {
                message: "Quota refresh task ended unexpectedly".to_string(),
            })?;
        }

        Ok(())
    }

    pub fn tick(&mut self) -> Result<()> {
        self.state.advance_animation();
        self.maybe_spawn_login();
        self.drain_events()
    }
}

pub fn run(state: AppState) -> Result<bool> {
    run_app(App::new(state))
}

pub fn run_app(mut app: App) -> Result<bool> {
    let mut terminal = setup_terminal()?;
    let result = run_loop(&mut terminal, &mut app);
    restore_terminal(&mut terminal)?;
    result?;
    Ok(app.launch_requested())
}

fn run_loop(terminal: &mut TuiTerminal, app: &mut App) -> Result<()> {
    while !app.should_quit() {
        app.state.advance_animation();
        terminal.draw(|frame| ui::render(frame, &app.state))?;

        app.maybe_spawn_login();

        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key_event) = event::read()? {
                if key_event.kind != KeyEventKind::Release {
                    app.handle_key_event(key_event)?;
                }
            }
        }

        app.drain_events()?;
    }

    Ok(())
}

type TuiTerminal = Terminal<CrosstermBackend<io::Stdout>>;

fn setup_terminal() -> Result<TuiTerminal> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;
    Ok(terminal)
}

fn restore_terminal(terminal: &mut TuiTerminal) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    terminal::disable_raw_mode()?;
    Ok(())
}

fn read_profile_auth(codex_home: &Path, profile_id: &str) -> Result<crate::auth::AuthDotJson> {
    let path = profile_auth_file(codex_home, profile_id);
    let bytes =
        std::fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("failed to parse {}", path.display()))
}

fn drain_receiver(receiver: &mut Option<mpsc::Receiver<AppEvent>>) -> (Vec<AppEvent>, bool) {
    let Some(rx) = receiver.take() else {
        return (Vec::new(), false);
    };

    let mut events = Vec::new();
    let mut disconnected = false;
    loop {
        match rx.try_recv() {
            Ok(event) => events.push(event),
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                disconnected = true;
                break;
            }
        }
    }

    if !disconnected {
        *receiver = Some(rx);
    }

    (events, disconnected)
}

fn run_async<F, T>(future: F) -> Result<T>
where
    F: std::future::Future<Output = Result<T>>,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        tokio::task::block_in_place(|| handle.block_on(future))
    } else {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("failed to build Tokio runtime")?;
        runtime.block_on(future)
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    use super::*;
    use crate::app::state::{AppMode, AppState};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        }
    }

    fn app_in_menu(input: &str, selection: usize) -> App {
        let mut state = AppState::default();
        state.input_buffer = input.to_string();
        state.input_cursor = input.len();
        state.mode = AppMode::CommandMenu { selection };
        App::new(state)
    }

    #[test]
    fn slash_on_empty_input_enters_menu() {
        let mut app = App::new(AppState::default());
        app.handle_key_event(key(KeyCode::Char('/'))).unwrap();
        assert_eq!(app.state.mode, AppMode::CommandMenu { selection: 0 });
        assert_eq!(app.state.input_buffer, "/");
    }

    #[test]
    fn down_increments_selection() {
        let mut app = app_in_menu("/", 0);
        app.handle_key_event(key(KeyCode::Down)).unwrap();
        assert_eq!(app.state.mode, AppMode::CommandMenu { selection: 1 });
    }

    #[test]
    fn selection_wraps_at_end() {
        // "/" matches all 8 commands; selection at last item wraps to 0
        let last = crate::app::events::COMMANDS.len() - 1;
        let mut app = app_in_menu("/", last);
        app.handle_key_event(key(KeyCode::Down)).unwrap();
        assert_eq!(app.state.mode, AppMode::CommandMenu { selection: 0 });
    }

    #[test]
    fn up_wraps_from_zero() {
        // "/" matches all 8 commands; Up from 0 wraps to last item
        let mut app = app_in_menu("/", 0);
        app.handle_key_event(key(KeyCode::Up)).unwrap();
        let last = crate::app::events::COMMANDS.len() - 1;
        assert_eq!(app.state.mode, AppMode::CommandMenu { selection: last });
    }

    #[test]
    fn enter_no_op_on_empty_list() {
        let mut app = app_in_menu("/zzz", 0);
        app.handle_key_event(key(KeyCode::Enter)).unwrap();
        // Must stay in CommandMenu — no panic, no transition
        assert!(matches!(app.state.mode, AppMode::CommandMenu { .. }));
    }

    #[test]
    fn enter_executes_and_exits_menu() {
        // "/hel" uniquely matches /help (index 0 of filtered list)
        let mut app = app_in_menu("/hel", 0);
        app.handle_key_event(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.state.mode, AppMode::Main);
        assert!(app.state.input_buffer.is_empty());
        // /help sets status_message
        assert!(app.state.status_message.is_some());
    }

    #[test]
    fn esc_clears_and_exits_menu() {
        let mut app = app_in_menu("/add", 0);
        app.handle_key_event(key(KeyCode::Esc)).unwrap();
        assert_eq!(app.state.mode, AppMode::Main);
        assert!(app.state.input_buffer.is_empty());
    }

    #[test]
    fn backspace_to_empty_exits_menu() {
        // input is "/" (one char) — backspace empties it and exits menu
        let mut app = app_in_menu("/", 0);
        app.handle_key_event(key(KeyCode::Backspace)).unwrap();
        assert_eq!(app.state.mode, AppMode::Main);
        assert!(app.state.input_buffer.is_empty());
    }

    #[test]
    fn backspace_mid_word_stays_in_menu() {
        // input is "/hel" — backspace removes 'l', stays in CommandMenu
        let mut app = app_in_menu("/hel", 0);
        app.handle_key_event(key(KeyCode::Backspace)).unwrap();
        assert!(matches!(app.state.mode, AppMode::CommandMenu { .. }));
        assert_eq!(app.state.input_buffer, "/he");
    }

    #[test]
    fn login_success_clears_background_receiver() {
        let mut app = App::new(AppState::default());
        app.login_event_rx = Some(closed_receiver());

        app.handle_event(AppEvent::LoginSucceeded {
            profile_id: "personal".to_string(),
        })
        .unwrap();

        assert!(app.login_event_rx.is_none());
    }

    #[test]
    fn login_failure_clears_background_receiver() {
        let mut app = App::new(AppState::default());
        app.login_event_rx = Some(closed_receiver());

        app.handle_event(AppEvent::LoginFailed {
            message: "boom".to_string(),
        })
        .unwrap();

        assert!(app.login_event_rx.is_none());
    }

    #[test]
    fn cancel_login_clears_background_receiver() {
        let mut app = App::new(AppState::default());
        app.state.mode = AppMode::Login(LoginState::WaitingForBrowser {
            auth_url: "https://auth.example.com".to_string(),
        });
        app.login_event_rx = Some(closed_receiver());

        app.cancel_login();

        assert!(app.login_event_rx.is_none());
        assert!(matches!(app.state.mode, AppMode::Main));
    }

    #[test]
    fn quota_success_clears_background_receiver_and_loading_state() {
        let mut app = App::new(AppState::default());
        app.quota_event_rx = Some(closed_receiver());
        app.state.quota_loading = true;

        app.handle_event(AppEvent::QuotaLoaded {
            snapshot: crate::usage::QuotaSnapshot {
                primary_used_percent: None,
                primary_resets_at: None,
                primary_window_seconds: None,
                secondary_used_percent: None,
                secondary_resets_at: None,
                secondary_window_seconds: None,
                credits_balance: None,
                has_credits: None,
                unlimited: None,
                plan_type: None,
            },
        })
        .unwrap();

        assert!(app.quota_event_rx.is_none());
        assert!(!app.state.quota_loading);
    }

    #[test]
    fn quota_failure_clears_background_receiver_and_loading_state() {
        let mut app = App::new(AppState::default());
        app.quota_event_rx = Some(closed_receiver());
        app.state.quota_loading = true;

        app.handle_event(AppEvent::QuotaFailed {
            message: "boom".to_string(),
        })
        .unwrap();

        assert!(app.quota_event_rx.is_none());
        assert!(!app.state.quota_loading);
    }

    fn closed_receiver() -> mpsc::Receiver<AppEvent> {
        let (_tx, rx) = mpsc::channel();
        rx
    }
}
