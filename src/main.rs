use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;

use palette::Paths;

mod cli;

use cli::args::{Cli, Command, FavCommand};
use cli::{colours, desktop, looks, switch, sync, themes, wallpapers};

/// `palette list | head` should stop quietly, like other Unix tools. Rust ignores `SIGPIPE`,
/// so a write to a closed pipe returns an error and `println!` panics on it ("failed printing
/// to stdout: Broken pipe"); the default signal ends the process instead.
/// Declared by hand, one function, rather than a `libc` dependency.
#[cfg(unix)]
fn quiet_broken_pipe() {
    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
    }
    const SIGPIPE: i32 = 13; // the same on macOS and Linux
    const SIG_DFL: usize = 0;
    // SAFETY: called first thing in main, before any thread exists; resets one signal.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

#[cfg(not(unix))]
fn quiet_broken_pipe() {}

fn main() -> ExitCode {
    quiet_broken_pipe();
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let paths = &Paths::from_env()?;
    match cli.command {
        Command::List { words } => switch::list(paths, &words.join(" ")),
        Command::Current => switch::current(paths),
        Command::Set {
            name,
            wallpaper,
            dry_run,
        } => switch::set(paths, &name, wallpaper.as_deref(), dry_run),
        Command::Next(args) => switch::step(paths, 1, args),
        Command::Prev(args) => switch::step(paths, -1, args),
        Command::Undo => switch::undo(paths),
        Command::Refresh => switch::refresh(paths),
        Command::Recent => switch::recent(paths),
        Command::Fav { command } => switch::fav(paths, command.unwrap_or(FavCommand::List)),
        Command::Pin { app, theme, clear } => {
            switch::pin(paths, app.as_deref(), theme.as_deref(), clear)
        }
        Command::Rename { theme, name, clear } => {
            switch::rename(paths, &theme, name.as_deref(), clear)
        }
        Command::Hotkey { combo } => switch::hotkey(paths, combo),
        Command::Glass(args) => looks::glass(paths, args),
        Command::Zed {
            kind,
            glass,
            strength,
        } => looks::zed(paths, kind.or(glass), strength),
        Command::Obsidian { ring, dim } => looks::obsidian(paths, ring, dim),
        Command::Font(args) => looks::font(paths, args),
        Command::Performance(args) => looks::performance(paths, args),
        Command::Ui(args) => looks::ui(paths, args),
        Command::Log { state, lines } => looks::log(paths, state, lines),
        Command::Check(args) => colours::check(paths, args),
        Command::Colours {
            theme,
            set,
            reset,
            fix,
        } => colours::colours(paths, theme, set, reset, fix),
        Command::Desktop { tool, command } => desktop::desktop(paths, tool.as_deref(), command),
        Command::Bg { command } => wallpapers::bg(paths, command),
        Command::New(args) => wallpapers::new(paths, args),
        Command::Catalog { words, sheet } => {
            themes::catalog(paths, &words.join(" "), sheet.as_deref())
        }
        Command::Install { source, name } => themes::install(paths, &source, name.as_deref()),
        Command::Update { names } => themes::update(paths, names),
        Command::Remove { name } => themes::remove(paths, &name),
        Command::Init { dry_run, remove } => sync::init(paths, remove, dry_run),
        Command::Apps { command } => sync::apps(paths, command),
        Command::Imported { action, app } => sync::imported(paths, action.as_deref(), app),
        Command::Doctor => sync::doctor(paths),
        Command::Verify { app } => sync::verify(paths, app.as_deref()),
        Command::CatchUp { app } => sync::catch_up(paths, &app),
        Command::Tools { command } => sync::tools(paths, command),
        Command::Export(args) => sync::export(paths, args),
        Command::Import { dir, dry_run } => sync::import(paths, &dir, dry_run),
        Command::Schedule { command } => sync::schedule(paths, command),
    }
}
