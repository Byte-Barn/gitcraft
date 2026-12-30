use clap::{CommandFactory, Parser};

mod commands;
mod utils;

const BUILD_RS_CHECKSUM: &str = env!("BUILD_RS_CHECKSUM");

#[derive(Parser)]
#[command(name = "gitcraft")]
#[command(about = "📦 Scaffold GitHub and GitLab templates and CI", long_about = None)]
#[command(version = option_env!("APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")))]
struct Cli {
    #[command(subcommand)]
    command: Option<commands::Command>,

    /// With `add` or `undo`: show what would change without changing anything
    #[arg(long = "dry-run", global = true)]
    dry_run: bool,

    /// Show detailed version information
    #[arg(long = "build-info", help = "Display detailed build information")]
    build_info: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    if cli.build_info {
        print_build_info();
        return Ok(());
    }

    utils::journal::set_dry_run(cli.dry_run);

    match cli.command {
        Some(commands::Command::Completions { shell }) => {
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "gitcraft", &mut std::io::stdout());
            Ok(())
        }
        Some(command) => command.run(),
        None => {
            // If no subcommand is provided, show help
            let mut cmd = Cli::command();
            cmd.print_help()?;
            Ok(())
        }
    }
}

fn print_build_info() {
    let version = option_env!("APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));

    println!("Version: {}", version);
    println!("Build SHA256: {}", BUILD_RS_CHECKSUM);
    println!("Build Time: {}", env!("BUILD_TIME"));
}
