use crate::accounts::{ProfileRecord, ProfileRegistry};
use crate::usage::QuotaSnapshot;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppMode {
    Main,
    Login(LoginState),
    ConfirmRemove(ConfirmRemoveState),
    CommandMenu { selection: usize },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoginState {
    Starting,
    WaitingForBrowser { auth_url: String },
    Failed { message: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfirmRemoveState {
    pub profile_id: String,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub registry: ProfileRegistry,
    pub selected_index: usize,
    pub mode: AppMode,
    pub quota_snapshot: Option<QuotaSnapshot>,
    pub quota_loading: bool,
    pub quota_error: Option<String>,
    pub status_message: Option<String>,
    pub input_buffer: String,
    pub input_cursor: usize,
    pub animation_tick: usize,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            registry: ProfileRegistry::default(),
            selected_index: 0,
            mode: AppMode::Main,
            quota_snapshot: None,
            quota_loading: false,
            quota_error: None,
            status_message: None,
            input_buffer: String::new(),
            input_cursor: 0,
            animation_tick: 0,
        }
    }
}

impl AppState {
    pub fn from_registry(registry: ProfileRegistry) -> Self {
        let selected_index = registry
            .active_profile
            .as_deref()
            .and_then(|active| {
                registry
                    .profiles
                    .iter()
                    .position(|profile| profile.id == active)
            })
            .unwrap_or(0);

        Self {
            registry,
            selected_index,
            mode: AppMode::Main,
            quota_snapshot: None,
            quota_loading: false,
            quota_error: None,
            status_message: None,
            input_buffer: String::new(),
            input_cursor: 0,
            animation_tick: 0,
        }
    }

    pub fn profiles(&self) -> &[ProfileRecord] {
        &self.registry.profiles
    }

    pub fn selected_profile(&self) -> Option<&ProfileRecord> {
        self.registry.profiles.get(self.selected_index)
    }

    pub fn active_profile_id(&self) -> Option<&str> {
        self.registry.active_profile.as_deref()
    }

    pub fn selected_profile_id(&self) -> Option<&str> {
        self.selected_profile().map(|profile| profile.id.as_str())
    }

    pub fn select_profile_id(&mut self, profile_id: &str) -> bool {
        match self
            .registry
            .profiles
            .iter()
            .position(|profile| profile.id == profile_id)
        {
            Some(index) => {
                self.selected_index = index;
                true
            }
            None => false,
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.registry.profiles.len();
        if len == 0 {
            self.selected_index = 0;
            return;
        }

        let current = self.selected_index.min(len - 1) as isize;
        self.selected_index = (current + delta).rem_euclid(len as isize) as usize;
    }

    pub fn clamp_selection(&mut self) {
        if self.registry.profiles.is_empty() {
            self.selected_index = 0;
        } else {
            self.selected_index = self.selected_index.min(self.registry.profiles.len() - 1);
        }
    }

    pub fn input_insert(&mut self, ch: char) {
        self.input_buffer.insert(self.input_cursor, ch);
        self.input_cursor += ch.len_utf8();
    }

    pub fn input_backspace(&mut self) {
        if self.input_cursor > 0 {
            let prev = self.input_buffer[..self.input_cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.input_buffer.drain(prev..self.input_cursor);
            self.input_cursor = prev;
        }
    }

    pub fn input_clear(&mut self) {
        self.input_buffer.clear();
        self.input_cursor = 0;
    }

    pub fn input_is_empty(&self) -> bool {
        self.input_buffer.is_empty()
    }

    pub fn input_move_left(&mut self) {
        if self.input_cursor > 0 {
            self.input_cursor = self.input_buffer[..self.input_cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    pub fn input_move_right(&mut self) {
        if self.input_cursor < self.input_buffer.len() {
            self.input_cursor = self.input_buffer[self.input_cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.input_cursor + i)
                .unwrap_or(self.input_buffer.len());
        }
    }

    pub fn advance_animation(&mut self) {
        self.animation_tick = self.animation_tick.wrapping_add(1);
    }
}
