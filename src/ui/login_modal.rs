use ratatui::layout::{Alignment, Rect};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::state::LoginState;

pub fn render_login_progress(state: &LoginState) -> String {
    match state {
        LoginState::Starting => "Starting browser login...".to_string(),
        LoginState::WaitingForBrowser { auth_url } => format!(
            "Open this link in your browser\n\n{auth_url}\n\nPress Esc to cancel"
        ),
        LoginState::Failed { message } => format!("Login failed\n\n{message}\n\nPress Esc to close"),
    }
}

pub fn render_login_modal(frame: &mut Frame, area: Rect, state: &LoginState) {
    let widget = Paragraph::new(render_login_progress(state))
        .alignment(Alignment::Left)
        .block(Block::default().borders(Borders::ALL).title("Add Account"));
    frame.render_widget(Clear, area);
    frame.render_widget(widget, area);
}
