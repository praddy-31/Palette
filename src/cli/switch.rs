use std::io::IsTerminal;

use anyhow::Result;
use palette::theme::{self, Mode, Origin, Theme};
use palette::{Change, Effect, Outcome, Paths, Switch, effects, state};

use super::args::{FavCommand, StepArgs};

fn cycle(favourites: bool, all: bool) -> Option<palette::favourites::Cycle> {
    use palette::favourites::Cycle;
    match (favourites, all) {
        (true, _) => Some(Cycle::Favourites),
        (_, true) => Some(Cycle::All),
        _ => None,
    }
}

pub fn fav(paths: &Paths, command: FavCommand) -> Result<()> {
    use palette::favourites as f;
    match command {
        FavCommand::List => {
            let favs = f::list(paths)?;
            if favs.is_empty() {
                println!("No favourites yet. Add one: palette fav add <theme>");
            }
            for name in &favs {
                println!("★ {name}");
            }
            let cycle = palette::settings::load(paths)?.next_cycles;
            println!("`palette next` steps through: {}", cycle.as_str());
        }
        FavCommand::Add { theme } => {
            if f::add(paths, &theme)? {
                println!(
                    "★ {theme} added ({} of {})",
                    f::list(paths)?.len(),
                    f::MAX_FAVOURITES
                );
            } else {
                println!("{theme} already is a favourite");
            }
        }
        FavCommand::Remove { theme } => {
            if f::remove(paths, &theme)? {
                println!("{theme} is no longer a favourite");
            } else {
                println!("{theme} wasn't a favourite");
            }
        }
        FavCommand::Cycle { what } => {
            f::set_cycle(paths, f::Cycle::parse(&what)?)?;
            println!("`palette next`/`prev` and the bar pill now step through: {what}");
        }
        FavCommand::Scroll { on } => {
            let on = f::set_bar_scroll(paths, on)?;
            let state = if on { "on" } else { "off" };
            println!("Scrolling on the bar's theme pill switches theme: {state}");
        }
    }
    Ok(())
}

pub fn list(paths: &Paths, q: &str) -> Result<()> {
    let current = state::current_theme(paths)?;
    let names = palette::settings::load(paths).unwrap_or_default().names;
    let colour = colour_out();
    let mut shown = 0;
    for (name, origin) in theme::list(paths)? {
        let mark = if current.as_deref() == Some(name.as_str()) {
            "*"
        } else {
            " "
        };
        let origin = match origin {
            Origin::Bundled => "bundled",
            Origin::User => "user",
        };
        let loaded = theme::load(paths, &name);
        if !q.trim().is_empty() {
            let Ok(t) = &loaded else { continue };
            if !palette::search::matches(&name, &palette::search::tags(&t.colors), q) {
                continue;
            }
        }
        let mode = match &loaded {
            Ok(t) if t.colors.mode == Mode::Light => "light",
            Ok(_) => "",
            Err(_) => "invalid",
        };
        // installed / yours, and edited; bundled themes say so.
        let origin = match loaded.as_ref().map(theme::badges) {
            Ok(b) if !b.is_empty() && origin == "user" => b.join(","),
            Ok(b) if !b.is_empty() => format!("{origin},{}", b.join(",")),
            _ => origin.to_string(),
        };
        let strip = match (&loaded, colour) {
            (Ok(t), true) => format!("{}  ", swatches(t)),
            _ => String::new(),
        };
        let title = names
            .get(&name)
            .map(|t| format!("  \"{t}\""))
            .unwrap_or_default();
        println!("{mark} {strip}{name:<24} {origin:<16} {mode}{title}");
        shown += 1;
    }
    no_match(shown, q);
    Ok(())
}

/// Colours only for a terminal, and never when NO_COLOR is set (no-color.org).
pub fn colour_out() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// A search that found nothing says so (on stderr), instead of printing nothing: a typo
/// (`palette list purpel`) looked the same as an empty result.
pub fn no_match(shown: usize, q: &str) {
    if shown == 0 && !q.trim().is_empty() {
        eprintln!(
            "No theme matches `{}`. Words: dark, light, warm, cool, calm, vivid, mono, soft, \
             high-contrast, colour names (red … pink), or part of a name.",
            q.trim()
        );
    }
}

/// A strip of 24-bit colour blocks (terminal escape codes).
pub fn swatches(theme: &Theme) -> String {
    const KEYS: [&str; 9] = [
        "background",
        "foreground",
        "accent",
        "red",
        "yellow",
        "green",
        "cyan",
        "blue",
        "magenta",
    ];
    KEYS.iter()
        .filter_map(|k| {
            let hex = theme.colors.get(k).trim_start_matches('#');
            let channel = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
            let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
            Some(format!("\x1b[48;2;{r};{g};{b}m  \x1b[0m"))
        })
        .collect()
}

pub fn hotkey(paths: &Paths, combo: Option<String>) -> Result<()> {
    match combo {
        None => println!("{}", palette::settings::load(paths)?.hotkey),
        Some(combo) => println!(
            "Hotkey set to {} (the Palette app picks it up when it next opens a window)",
            palette::set_hotkey(paths, &combo)?
        ),
    }
    Ok(())
}

pub fn pin(paths: &Paths, app: Option<&str>, theme: Option<&str>, clear: bool) -> Result<()> {
    let Some(app) = app else {
        let pins = palette::pins(paths)?;
        if pins.is_empty() {
            println!(
                "No pinned apps: every app follows the main theme (`palette pin <app> <theme>`)."
            );
        }
        for p in pins {
            let note = if p.missing {
                "  (theme gone: follows the main theme; `--clear`)"
            } else {
                ""
            };
            println!("  {:<14} {}{note}", p.app, palette::title(paths, &p.theme));
        }
        return Ok(());
    };
    match (theme, clear) {
        (None, false) => {
            let pins = palette::pins(paths)?;
            match pins.iter().find(|p| p.app == app) {
                Some(p) => println!("{app} keeps {}", palette::title(paths, &p.theme)),
                None => println!("{app} follows the main theme"),
            }
            return Ok(());
        }
        (t, _) => {
            let done = palette::pin(paths, app, t)?;
            match t {
                Some(t) => println!(
                    "{app} keeps {} whatever you switch to",
                    palette::title(paths, &palette::resolve(paths, t))
                ),
                None => println!("{app} follows the main theme again"),
            }
            if let Some(s) = done {
                print_effects(&s.effects);
            }
        }
    }
    Ok(())
}

pub fn report(s: &Switch, paths: &Paths) {
    for w in &s.warnings {
        eprintln!("warning: {w}");
    }
    if s.dry_run {
        println!("Would switch to {} (dry run, nothing written):", s.theme);
    } else {
        let title = palette::title(paths, &s.theme);
        let shown = if title == s.theme {
            title
        } else {
            format!("{title} ({})", s.theme)
        };
        println!("Switched to {shown} -> {}", paths.current().display());
    }
    print_changes(s);
    print_effects(&s.effects);
}

/// One line per file: new, changed or unchanged (and copied from the theme folder).
fn print_changes(s: &Switch) {
    for (file, change) in &s.changes {
        let (sign, word) = match change {
            Change::New => ('+', "new"),
            Change::Changed => ('~', "changed"),
            Change::Unchanged => ('=', "unchanged"),
        };
        let note = if s.overrides.contains(file) {
            ", from theme folder"
        } else {
            ""
        };
        println!("  {sign} {file:<18} {word}{note}");
    }
}

pub fn print_effects(effects: &[Effect]) {
    let shown = effects.iter().filter(|(_, o)| {
        *o != Outcome::Skipped(effects::NOT_INSTALLED.into())
            && *o != Outcome::Skipped(effects::OFF.into())
    });
    for (what, outcome) in shown {
        let line = match outcome {
            Outcome::Done(m) => format!("ok  {m}"),
            Outcome::Unchanged(m) => format!("=   {m}"),
            Outcome::Skipped(m) => format!("-   {m}"),
            Outcome::Failed(m) => format!("!!  failed: {m}"),
        };
        println!("  {what:<14} {line}");
    }
}

pub fn refresh(paths: &Paths) -> Result<()> {
    let s = palette::refresh(paths)?;
    println!("Re-applied {}: every app reloaded (no Undo step)", s.theme);
    print_changes(&s);
    print_effects(&s.effects);
    Ok(())
}

pub fn current(paths: &Paths) -> Result<()> {
    match state::current_theme(paths)? {
        Some(name) => println!("{name}"),
        None => println!("(none: run `palette set <theme>`)"),
    }
    Ok(())
}

pub fn set(paths: &Paths, name: &str, wallpaper: Option<&str>, dry_run: bool) -> Result<()> {
    let switch = palette::switch_with_wallpaper(paths, name, wallpaper, dry_run)?;
    report(&switch, paths);
    Ok(())
}

pub fn step(paths: &Paths, by: isize, args: StepArgs) -> Result<()> {
    let cycle = cycle(args.favourites, args.all);
    report(&palette::step(paths, by, cycle, args.dry_run)?, paths);
    Ok(())
}

pub fn undo(paths: &Paths) -> Result<()> {
    let (name, effects) = palette::undo(paths)?;
    println!("Back to {name}");
    print_effects(&effects);
    Ok(())
}

pub fn rename(paths: &Paths, theme: &str, name: Option<&str>, clear: bool) -> Result<()> {
    if name.is_none() && !clear {
        println!("{}", palette::title(paths, &palette::resolve(paths, theme)));
    } else {
        let theme = palette::resolve(paths, theme);
        let shown = palette::rename(paths, &theme, name)?;
        if shown == theme {
            println!("{theme} is shown by its own name");
        } else {
            println!("{theme} is shown as \"{shown}\"");
        }
    }
    Ok(())
}

pub fn recent(paths: &Paths) -> Result<()> {
    let current = state::current_theme(paths)?;
    for name in palette::favourites::recents(paths) {
        let mark = if current.as_deref() == Some(name.as_str()) {
            "*"
        } else {
            " "
        };
        println!("{mark} {name}");
    }
    Ok(())
}
