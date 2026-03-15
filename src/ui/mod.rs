pub mod accounts_list;
pub mod command_menu;
pub mod confirm_dialog;
pub mod login_modal;
pub mod quota_panel;
pub mod status_bar;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::events::filtered_commands;
use crate::app::state::{AppMode, AppState};

pub fn render(frame: &mut Frame, state: &AppState) {
    let fixed = centered_fixed_rect(80, 24, frame.area());

    let in_command_menu = matches!(state.mode, AppMode::CommandMenu { .. });

    let outer_constraints = if in_command_menu {
        let menu_height = filtered_commands(&state.input_buffer).len().min(8) as u16;
        vec![
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(menu_height),
        ]
    } else {
        vec![Constraint::Min(0), Constraint::Length(1)]
    };

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints(outer_constraints)
        .split(fixed);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(outer[0]);

    let details = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(body[1]);

    frame.render_widget(accounts_list::accounts_list_widget(state), body[0]);
    frame.render_widget(detail_widget(state), details[0]);
    frame.render_widget(quota_panel::quota_panel_widget(state), details[1]);
    frame.render_widget(status_bar::input_box_widget(state), outer[1]);

    if in_command_menu {
        frame.render_widget(command_menu::command_menu_widget(state), outer[2]);
    } else if let AppMode::Login(login_state) = &state.mode {
        login_modal::render_login_modal(frame, centered_rect(fixed), login_state);
    } else if let AppMode::ConfirmRemove(confirm_state) = &state.mode {
        confirm_dialog::render_confirm_dialog(frame, centered_rect(fixed), confirm_state);
    }
}

fn detail_widget(state: &AppState) -> Paragraph<'static> {
    let content = match state.selected_profile() {
        Some(profile) => format!(
            "Selected: {}\nEmail: {}\nPlan: {}\nAccount ID: {}",
            profile.id,
            profile.email.as_deref().unwrap_or("unknown"),
            profile.plan_type.as_deref().unwrap_or("unknown"),
            profile.account_id.as_deref().unwrap_or("unknown"),
        ),
        None => "No profile selected".to_string(),
    };

    Paragraph::new(content).block(Block::default().borders(Borders::ALL).title("Details"))
}

fn centered_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(20),
            Constraint::Percentage(60),
            Constraint::Percentage(20),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(15),
            Constraint::Percentage(70),
            Constraint::Percentage(15),
        ])
        .split(vertical[1])[1]
}

/// Returns a Rect of exactly `width`×`height` centered within `area`.
/// If the terminal is smaller than the requested size, clamps to the available area.
pub fn centered_fixed_rect(width: u16, height: u16, area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    ratatui::layout::Rect {
        x: area.x + x,
        y: area.y + y,
        width: w,
        height: h,
    }
}
