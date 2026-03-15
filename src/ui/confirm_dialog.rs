use ratatui::layout::{Alignment, Rect};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::state::ConfirmRemoveState;

pub fn render_confirm_dialog(
    frame: &mut Frame,
    area: Rect,
    confirm_state: &ConfirmRemoveState,
) {
    let content = format!(
        "Remove profile {}\n\nPress Enter to confirm or Esc to cancel",
        confirm_state.label
    );
    let widget = Paragraph::new(content)
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL).title("Confirm Remove"));
    frame.render_widget(Clear, area);
    frame.render_widget(widget, area);
}
