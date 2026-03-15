use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::events::filtered_commands;
use crate::app::state::{AppMode, AppState};

pub fn command_menu_widget(state: &AppState) -> Paragraph<'static> {
    let selection = match state.mode {
        AppMode::CommandMenu { selection } => selection,
        _ => 0,
    };

    let matches = filtered_commands(&state.input_buffer);
    let clamped = selection.min(matches.len().saturating_sub(1));

    let lines: Vec<Line<'static>> = matches
        .into_iter()
        .enumerate()
        .map(|(i, (name, desc))| {
            if i == clamped {
                Line::from(vec![
                    Span::styled(
                        format!("\u{25b6} {:<14}", name),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        desc.to_string(),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            } else {
                Line::from(vec![
                    Span::raw(format!("  {:<14}", name)),
                    Span::styled(desc.to_string(), Style::default().fg(Color::DarkGray)),
                ])
            }
        })
        .collect();

    Paragraph::new(lines)
}
