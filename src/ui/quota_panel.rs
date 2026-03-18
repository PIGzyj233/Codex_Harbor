use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::state::AppState;

const BAR_SEGMENTS: usize = 20;
const BAR_FILLED: &str = "█";
const BAR_EMPTY: &str = "░";
const LOADING_FRAMES: [&str; 4] = ["Loading   ", "Loading.  ", "Loading.. ", "Loading..."];

/// Format window_seconds into a human-readable label like "5h" or "Week".
fn window_label(seconds: Option<i32>) -> &'static str {
    match seconds {
        Some(s) if s >= 604800 => "Week",
        Some(s) if s >= 86400 => "Day",
        Some(s) if s >= 3600 => match s / 3600 {
            1 => "1h",
            2 => "2h",
            3 => "3h",
            4 => "4h",
            5 => "5h",
            _ => "Hours",
        },
        _ => "5h", // default fallback
    }
}

/// Format a unix timestamp as a relative duration from now, e.g. "2h 15m".
fn format_reset_relative(resets_at: i64) -> String {
    let now = chrono::Utc::now().timestamp();
    let diff = resets_at - now;
    if diff <= 0 {
        return "now".to_string();
    }
    let days = diff / 86400;
    let hours = (diff % 86400) / 3600;
    let mins = (diff % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

/// Pick color based on used_percent: green < 50, yellow 50-75, red > 75.
fn bar_color(used_percent: f64) -> Color {
    if used_percent > 90.0 {
        Color::Red
    } else if used_percent > 75.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

/// Render a single progress bar line as a Vec of Spans.
fn render_bar_line(label: &str, used_percent: f64) -> Line<'static> {
    let remaining = 100.0 - used_percent;
    let remaining_ratio = (remaining / 100.0).clamp(0.0, 1.0);
    let filled = (remaining_ratio * BAR_SEGMENTS as f64).round() as usize;
    let filled = filled.min(BAR_SEGMENTS);
    let empty = BAR_SEGMENTS.saturating_sub(filled);
    let color = bar_color(used_percent);

    Line::from(vec![
        Span::styled(format!("  {label:<5}"), Style::default()),
        Span::raw("["),
        Span::styled(BAR_FILLED.repeat(filled), Style::default().fg(color)),
        Span::styled(
            BAR_EMPTY.repeat(empty),
            Style::default().fg(Color::DarkGray),
        ),
        Span::raw("] "),
        Span::styled(format!("{remaining:.0}%"), Style::default().fg(color)),
    ])
}

fn loading_text(tick: usize) -> &'static str {
    LOADING_FRAMES[(tick / 6) % LOADING_FRAMES.len()]
}

pub fn quota_panel_widget(state: &AppState) -> Paragraph<'static> {
    let title = match &state.quota_snapshot {
        Some(snap) => format!("Quota ({})", snap.plan_type.as_deref().unwrap_or("unknown")),
        None => "Quota".to_string(),
    };

    if !state.quota_loading {
        if let Some(message) = state.quota_error.as_deref() {
            return Paragraph::new(format!("Quota unavailable\n{message}"))
                .block(Block::default().borders(Borders::ALL).title(title));
        }
    }

    let mut lines: Vec<Line> = match &state.quota_snapshot {
        Some(snapshot) => {
            let mut lines: Vec<Line> = Vec::new();

            // Primary window (5h)
            if let Some(used) = snapshot.primary_used_percent {
                let label = window_label(snapshot.primary_window_seconds);
                lines.push(render_bar_line(label, used));
                if let Some(resets_at) = snapshot.primary_resets_at {
                    lines.push(Line::from(format!(
                        "         resets in {}",
                        format_reset_relative(resets_at)
                    )));
                }
                lines.push(Line::from(""));
            }

            // Secondary window (weekly)
            if let Some(used) = snapshot.secondary_used_percent {
                let label = window_label(snapshot.secondary_window_seconds);
                lines.push(render_bar_line(label, used));
                if let Some(resets_at) = snapshot.secondary_resets_at {
                    lines.push(Line::from(format!(
                        "         resets in {}",
                        format_reset_relative(resets_at)
                    )));
                }
                lines.push(Line::from(""));
            }

            // Credits
            if let Some(true) = snapshot.unlimited {
                lines.push(Line::from("  Credits: Unlimited"));
            } else if let Some(balance) = snapshot.credits_balance.as_deref() {
                lines.push(Line::from(format!("  Credits: {balance}")));
            }

            lines
        }
        None => Vec::new(),
    };

    if state.quota_loading {
        lines.splice(
            0..0,
            [
                Line::from(vec![
                    Span::raw("  "),
                    Span::styled(
                        loading_text(state.animation_tick),
                        Style::default().fg(Color::Cyan),
                    ),
                ]),
                Line::from("  Fetching latest usage..."),
                Line::from(""),
            ],
        );
    }

    if lines.is_empty() {
        lines.push(Line::from("  Press /quota to load"));
    }

    Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title(title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_label_5h() {
        assert_eq!(window_label(Some(18000)), "5h");
    }

    #[test]
    fn window_label_weekly() {
        assert_eq!(window_label(Some(604800)), "Week");
    }

    #[test]
    fn window_label_1h() {
        assert_eq!(window_label(Some(3600)), "1h");
    }

    #[test]
    fn window_label_default() {
        assert_eq!(window_label(None), "5h");
    }

    #[test]
    fn bar_color_green_below_50() {
        assert_eq!(bar_color(30.0), Color::Green);
    }

    #[test]
    fn bar_color_yellow_above_75() {
        assert_eq!(bar_color(80.0), Color::Yellow);
    }

    #[test]
    fn bar_color_red_above_90() {
        assert_eq!(bar_color(95.0), Color::Red);
    }

    #[test]
    fn format_reset_past_shows_now() {
        let past = chrono::Utc::now().timestamp() - 60;
        assert_eq!(format_reset_relative(past), "now");
    }

    #[test]
    fn format_reset_hours_and_mins() {
        let future = chrono::Utc::now().timestamp() + 7500; // 2h 5m
        let result = format_reset_relative(future);
        assert!(
            result.starts_with("2h"),
            "expected 2h prefix, got: {result}"
        );
    }

    #[test]
    fn loading_text_cycles() {
        assert_eq!(loading_text(0), "Loading   ");
        assert_eq!(loading_text(6), "Loading.  ");
        assert_eq!(loading_text(12), "Loading.. ");
        assert_eq!(loading_text(18), "Loading...");
    }
}
