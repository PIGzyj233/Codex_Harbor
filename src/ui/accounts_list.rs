use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::state::AppState;

pub fn render_accounts_list(state: &AppState) -> String {
    if state.profiles().is_empty() {
        return "No stored profiles".to_string();
    }

    state
        .profiles()
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let active_marker = if state.active_profile_id() == Some(profile.id.as_str()) {
                "[●]"
            } else {
                "   "
            };
            let selected_marker = if index == state.selected_index { ">" } else { " " };
            format!("{selected_marker} {active_marker} {}", profile.id)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn accounts_list_widget(state: &AppState) -> Paragraph<'static> {
    Paragraph::new(render_accounts_list(state))
        .block(Block::default().borders(Borders::ALL).title("Accounts"))
}
