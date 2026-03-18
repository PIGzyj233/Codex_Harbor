use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::state::AppState;

const LOADING_FRAMES: [&str; 4] = [
    "Refreshing quota   ",
    "Refreshing quota.  ",
    "Refreshing quota.. ",
    "Refreshing quota...",
];

fn loading_text(tick: usize) -> &'static str {
    LOADING_FRAMES[(tick / 6) % LOADING_FRAMES.len()]
}

pub fn input_box_widget(state: &AppState) -> Paragraph<'static> {
    if state.input_buffer.is_empty() {
        // Show placeholder text when empty
        let placeholder = if state.quota_loading {
            Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    loading_text(state.animation_tick).to_string(),
                    Style::default().fg(Color::Yellow),
                ),
            ])
        } else {
            match state.status_message.as_deref() {
                Some(msg) if !msg.is_empty() => Line::from(vec![
                    Span::styled("> ", Style::default().fg(Color::Cyan)),
                    Span::styled(msg.to_string(), Style::default().fg(Color::Yellow)),
                ]),
                _ => Line::from(vec![
                    Span::styled("> ", Style::default().fg(Color::Cyan)),
                    Span::styled(
                        "Type / for commands, ↑↓ to navigate".to_string(),
                        Style::default().fg(Color::DarkGray),
                    ),
                ]),
            }
        };
        Paragraph::new(placeholder)
    } else {
        let line = Line::from(vec![
            Span::styled("> ", Style::default().fg(Color::Cyan)),
            Span::raw(state.input_buffer.clone()),
        ]);
        Paragraph::new(line)
    }
}
