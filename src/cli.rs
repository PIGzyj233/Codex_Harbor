use std::path::PathBuf;

use clap::Parser;

#[derive(Clone, Debug, Parser)]
#[command(
    name = "clm",
    version,
    about = "Manage Codex-compatible ChatGPT OAuth profiles"
)]
pub struct Cli {
    #[arg(long)]
    pub codex_home: Option<PathBuf>,

    /// Switch to a profile by ID (headless, skips TUI)
    #[arg(long)]
    pub switch: Option<String>,

    /// After switching, launch `codex` (requires --switch)
    #[arg(long, requires = "switch")]
    pub launch: bool,
}
