use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = codex_login_manager::cli::Cli::parse();
    codex_login_manager::run(cli).await
}
