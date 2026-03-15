use crate::auth::LoginCancelHandle;

/// Parsed slash command from user input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Add,
    Delete,
    Launch,
    LaunchNext,
    Quota,
    Quit,
    Retry,
    Help,
}

/// All known command names for tab-completion.
pub const COMMAND_NAMES: &[&str] = &[
    "/add",
    "/delete",
    "/help",
    "/launch",
    "/launch-next",
    "/quota",
    "/quit",
    "/retry",
];

/// All known commands as (name, description) pairs.
/// `COMMAND_NAMES` is kept separately for the existing tab_complete function.
pub const COMMANDS: &[(&str, &str)] = &[
    ("/add",         "Add a new profile"),
    ("/delete",      "Remove selected profile"),
    ("/help",        "Show available commands"),
    ("/launch",      "Launch selected profile"),
    ("/launch-next", "Launch the next profile"),
    ("/quota",       "Refresh quota for profile"),
    ("/quit",        "Quit the application"),
    ("/retry",       "Retry the last operation"),
];

/// Return all commands whose name starts with `partial`.
/// The caller passes the raw input_buffer including the leading `/`.
pub fn filtered_commands(partial: &str) -> Vec<(&'static str, &'static str)> {
    COMMANDS
        .iter()
        .filter(|(name, _)| name.starts_with(partial))
        .copied()
        .collect()
}

/// Try to parse a command string like "/add" or "/launch-next".
/// Returns None for unknown commands.
pub fn parse_command(input: &str) -> Option<Command> {
    let trimmed = input.trim();
    match trimmed {
        "/add" => Some(Command::Add),
        "/delete" => Some(Command::Delete),
        "/launch" => Some(Command::Launch),
        "/launch-next" => Some(Command::LaunchNext),
        "/quota" => Some(Command::Quota),
        "/quit" => Some(Command::Quit),
        "/retry" => Some(Command::Retry),
        "/help" => Some(Command::Help),
        _ => None,
    }
}

/// Tab-complete a partial command input.
/// Returns the unique completion if exactly one matches, or None.
pub fn tab_complete(partial: &str) -> Option<&'static str> {
    let matches: Vec<&&str> = COMMAND_NAMES
        .iter()
        .filter(|name| name.starts_with(partial))
        .collect();
    if matches.len() == 1 {
        Some(matches[0])
    } else {
        None
    }
}

/// Internal action enum — now only used for non-command key actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    MoveUp,
    MoveDown,
    SwitchSelected,
    Confirm,
    Cancel,
    None,
}

#[derive(Clone)]
pub enum AppEvent {
    LoginStarted {
        auth_url: String,
        cancel_handle: Option<LoginCancelHandle>,
    },
    LoginSucceeded {
        profile_id: String,
    },
    LoginFailed {
        message: String,
    },
    QuotaLoaded {
        snapshot: crate::usage::QuotaSnapshot,
    },
    QuotaFailed {
        message: String,
    },
    CancelLogin,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_known_commands() {
        assert_eq!(parse_command("/add"), Some(Command::Add));
        assert_eq!(parse_command("/delete"), Some(Command::Delete));
        assert_eq!(parse_command("/launch"), Some(Command::Launch));
        assert_eq!(parse_command("/launch-next"), Some(Command::LaunchNext));
        assert_eq!(parse_command("/quota"), Some(Command::Quota));
        assert_eq!(parse_command("/quit"), Some(Command::Quit));
        assert_eq!(parse_command("/retry"), Some(Command::Retry));
        assert_eq!(parse_command("/help"), Some(Command::Help));
    }

    #[test]
    fn parse_unknown_command_returns_none() {
        assert_eq!(parse_command("/unknown"), None);
        assert_eq!(parse_command("add"), None);
        assert_eq!(parse_command(""), None);
    }

    #[test]
    fn parse_command_trims_whitespace() {
        assert_eq!(parse_command("  /quit  "), Some(Command::Quit));
    }

    #[test]
    fn tab_complete_unique_match() {
        assert_eq!(tab_complete("/qui"), Some("/quit"));
        assert_eq!(tab_complete("/a"), Some("/add"));
        assert_eq!(tab_complete("/d"), Some("/delete"));
        assert_eq!(tab_complete("/h"), Some("/help"));
    }

    #[test]
    fn tab_complete_ambiguous_returns_none() {
        // /launch and /launch-next both start with /la
        assert_eq!(tab_complete("/la"), None);
        // /quit and /quota both start with /qu
        assert_eq!(tab_complete("/qu"), None);
    }

    #[test]
    fn tab_complete_no_match_returns_none() {
        assert_eq!(tab_complete("/zzz"), None);
    }

    #[test]
    fn filtered_commands_all() {
        let results = filtered_commands("/");
        assert_eq!(results.len(), COMMANDS.len());
    }

    #[test]
    fn filtered_commands_unique() {
        let results = filtered_commands("/hel");
        assert_eq!(results, vec![("/help", "Show available commands")]);
    }

    #[test]
    fn filtered_commands_multiple() {
        let results = filtered_commands("/la");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, "/launch");
        assert_eq!(results[1].0, "/launch-next");
    }

    #[test]
    fn filtered_commands_no_match() {
        let results = filtered_commands("/zzz");
        assert!(results.is_empty());
    }
}
