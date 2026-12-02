//! Palette core. The CLI (`main.rs`) and, later, the Tauri UI both call into
//! this library, so no logic is duplicated between them.

pub mod atomic;
pub mod catalog;
pub mod colour;
pub mod doctor;
pub mod edits;
pub mod effects;
pub mod fetch;
pub mod font;
pub mod glass;
pub mod install;
pub mod jsonc;
pub mod launcher;
pub mod library;
pub mod log;
pub mod missing;
pub mod monochrome;
pub mod normalise;
pub mod paths;
pub mod pixels;
pub mod problem;
pub mod ranking;
pub mod render;
pub mod schedule;
pub mod search;
pub mod settings;
pub mod sheet;
pub mod state;
pub mod studio;
pub mod sync;
pub mod system;
pub mod targets;
pub mod theme;
pub mod thumbs;
pub mod tools;
pub mod verify;
pub mod wiring;
// Added in the "next five" round (kept together to ease merges).
pub mod check;
pub mod desktop;
pub mod favourites;
pub mod lock;

mod apps;
mod looks;
mod names;

use anyhow::{Result, bail};

pub use apps::{App, EXTRAS, TOLD_WHILE_RUNNING, apps, catch_up, init, set_app};
pub use effects::Effect;
pub use looks::{
    app_prefs, font, glass, herdr_frost, herdr_frost_on, obsidian_look, performance, readability,
    set_close_idle_settings, set_hotkey, set_log, set_monochrome, set_reopen, set_welcomed,
    zed_look,
};
pub use names::{Pin, pin, pins, rename, resolve, title, unpin_theme};
pub use paths::Paths;
pub use state::Change;
pub use system::Outcome;
pub use system::session::{SystemInfo, quick_switch_hint, system_info};

/// What `set` / `next` did, or would do with `dry_run`.
#[derive(Debug)]
pub struct Switch {
    pub theme: String,
    pub changes: Vec<(&'static str, Change)>,
    /// Files copied from the theme folder instead of rendered.
    pub overrides: Vec<&'static str>,
    pub warnings: Vec<String>,
    pub dry_run: bool,
    /// App reloads, appearance, wallpaper. Empty for a dry run.
    pub effects: Vec<Effect>,
}

/// Validate, render and (unless `dry_run`) activate a theme.
pub fn switch(paths: &Paths, name: &str, dry_run: bool) -> Result<Switch> {
    switch_with_wallpaper(paths, name, None, dry_run)
}

/// `palette set <theme> --wallpaper <name>`: switch and start on that one of
/// the theme's wallpapers instead of its default.
pub fn switch_with_wallpaper(
    paths: &Paths,
    name: &str,
    wallpaper: Option<&str>,
    dry_run: bool,
) -> Result<Switch> {
    let result = switch_inner(paths, name, wallpaper, dry_run);
    if !dry_run {
        match &result {
            Ok(s) => log::record(
                paths,
                &format!("set {}  {}", s.theme, log::summary(&s.effects)),
            ),
            Err(e) => log::record(paths, &format!("set {name} failed: {e:#}")),
        }
    }
    result
}

fn switch_inner(
    paths: &Paths,
    name: &str,
    wallpaper: Option<&str>,
    dry_run: bool,
) -> Result<Switch> {
    let name = &resolve(paths, name);
    let _lock = if dry_run {
        None
    } else {
        Some(lock::exclusive(paths)?)
    };
    let theme = theme::load(paths, name)?;
    let wallpaper = wallpaper
        .map(|w| effects::wallpaper_named(&theme, w))
        .transpose()?;
    let files = render::render_with(&theme, paths, wallpaper.as_deref())?;
    let changes = state::diff(paths, &files)?;
    let mut effects = Vec::new();
    if !dry_run {
        state::apply(paths, &theme.name, &files)?;
        let _ = favourites::record(paths, &theme.name); // history only: never fail a switch
        // Only the apps whose file changed reload: `palette set` to the active theme
        // reloads nothing; light/dark and the wallpaper follow the theme as before.
        let changed = changed_files(&changes);
        effects = effects::apply_only(paths, Some(&theme), wallpaper.as_deref(), Some(&changed));
    }
    Ok(Switch {
        theme: theme.name,
        changes,
        overrides: files
            .iter()
            .filter(|f| f.is_override)
            .map(|f| f.name)
            .collect(),
        warnings: theme.colors.warnings,
        dry_run,
        effects,
    })
}

/// `palette undo`: back to the previous theme. Returns its name and effects.
pub fn undo(paths: &Paths) -> Result<(String, Vec<Effect>)> {
    let _lock = lock::exclusive(paths)?;
    let Some(name) = state::step_back(paths)? else {
        bail!("nothing to undo: no earlier theme is kept");
    };
    // Rebuilt with today's settings: glass, readability and colour edits
    // are yours, not part of the theme, so Undo doesn't bring old ones back. A theme deleted
    // since keeps the files from back then.
    let theme = theme::load(paths, &name).ok();
    if let Some(t) = &theme {
        for file in render::render(t, paths)? {
            state::replace_file(paths, &file)?;
        }
    }
    let _ = favourites::record(paths, &name);
    let effects = effects::apply(paths, theme.as_ref(), None);
    log::record(
        paths,
        &format!("undo to {name}  {}", log::summary(&effects)),
    );
    Ok((name, effects))
}

/// The active theme, loaded. Errors if none is set.
pub fn current(paths: &Paths) -> Result<theme::Theme> {
    let Some(name) = state::current_theme(paths)? else {
        bail!(problem::Problem::NoThemeYet);
    };
    theme::load(paths, &name)
}

/// The theme named, or the active one.
pub fn theme_or_current(paths: &Paths, name: Option<&str>) -> Result<theme::Theme> {
    match name {
        Some(name) => theme::load(paths, name),
        None => current(paths),
    }
}

/// The theme `by` steps from the current one, among `cycle`'s themes (`None`:
/// the `next_cycles` setting). A current theme outside the cycle steps to
/// its first (or, going back, last) theme.
fn step_theme_in(paths: &Paths, by: isize, cycle: Option<favourites::Cycle>) -> Result<String> {
    let names = favourites::cycle_names(paths, cycle)?;
    if names.is_empty() {
        bail!("no themes found");
    }
    let len = names.len() as isize;
    let current = state::current_theme(paths)?;
    let index = match current.and_then(|c| names.iter().position(|n| *n == c)) {
        Some(i) => (i as isize + by).rem_euclid(len),
        None if by < 0 => len - 1,
        None => 0,
    };
    Ok(names[index as usize].clone())
}

/// After an upgrade, `current/` may lack files for newly supported apps
/// (Obsidian's CSS, say). Render just those into the active theme's folder,
/// so wiring a new app points at a file that exists. Not a theme switch, so
/// no extra `undo` step.
pub fn fill_missing_outputs(paths: &Paths) -> Result<()> {
    let Some(name) = state::current_theme(paths)? else {
        return Ok(());
    };
    let missing: Vec<&str> = targets::all()
        .filter_map(|t| t.output.as_ref())
        .map(|o| o.file)
        .filter(|f| !paths.current().join(f).is_file())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let theme = theme::load(paths, &name)?;
    for file in render::render(&theme, paths)? {
        if missing.contains(&file.name) {
            state::replace_file(paths, &file)?;
        }
    }
    Ok(())
}

/// Render one of the active theme's files again (`starship.toml` after the
/// Prompt page changed your config): no reloads, no undo step.
pub fn render_output(paths: &Paths, file: &str) -> Result<()> {
    let Some(name) = state::current_theme(paths)? else {
        return Ok(());
    };
    let theme = theme::load(paths, &name)?;
    for out in render::render(&theme, paths)? {
        if out.name == file {
            state::replace_file(paths, &out)?;
        }
    }
    Ok(())
}

/// `palette refresh`, Setup → Re-apply: render the active theme again (after editing a config
/// Palette copies, starship.toml say) and reload **every** app, for one that missed a change.
/// In place, like [`rerender`]: no Undo step.
pub fn refresh(paths: &Paths) -> Result<Switch> {
    let mut switch = match rerender_with(paths, None, true)? {
        Some(s) => s,
        None => bail!(problem::Problem::NoThemeYet),
    };
    if let Some(effect) = bar_scripts_effect(paths) {
        switch.effects.push(effect);
    }
    Ok(switch)
}

/// The bar's pill scripts brought up to this version, as a line for the report:
/// `None` when none needed it (or the bar isn't Palette's).
pub fn bar_scripts_effect(paths: &Paths) -> Option<effects::Effect> {
    let outcome = match desktop::bar::update_scripts(paths) {
        Ok(names) if names.is_empty() => return None,
        Ok(names) => {
            system::Outcome::Done(format!("updated to this version: {}", names.join(", ")))
        }
        Err(e) => system::Outcome::Failed(format!("{e:#}")),
    };
    Some(("bar scripts".into(), outcome))
}

/// After a setting changed (glass, Zed, Obsidian, monochrome, readability, colour edits): render
/// the active theme again **in place** and reload only the apps whose file changed.
/// `only` names the targets the setting is for (`None`: every app). No new generation, so
/// settings never use up Undo; no recents entry, no log line. `None` when no theme is active.
pub fn rerender(paths: &Paths, only: Option<&[&str]>) -> Result<Option<Switch>> {
    rerender_with(paths, only, false)
}

fn rerender_with(paths: &Paths, only: Option<&[&str]>, reload_all: bool) -> Result<Option<Switch>> {
    let _lock = lock::exclusive(paths)?;
    let Some(name) = state::current_theme(paths)? else {
        return Ok(None);
    };
    let theme = theme::load(paths, &name)?;
    let files = render::render_some(&theme, paths, only)?;
    let changes = state::diff(paths, &files)?;
    let changed = changed_files(&changes);
    for file in files.iter().filter(|f| changed.contains(&f.name)) {
        state::replace_file(paths, file)?;
    }
    let effects = match (reload_all, changed.is_empty()) {
        (true, _) => effects::apply_only(paths, None, None, None),
        (false, true) => Vec::new(),
        (false, false) => effects::apply_only(paths, None, None, Some(&changed)),
    };
    Ok(Some(Switch {
        theme: theme.name,
        changes,
        overrides: files
            .iter()
            .filter(|f| f.is_override)
            .map(|f| f.name)
            .collect(),
        warnings: theme.colors.warnings,
        dry_run: false,
        effects,
    }))
}

/// The files a render would write differently (new or changed).
fn changed_files(changes: &[(&'static str, state::Change)]) -> Vec<&'static str> {
    changes
        .iter()
        .filter(|(_, c)| !matches!(c, state::Change::Unchanged))
        .map(|(f, _)| *f)
        .collect()
}

/// `palette colours`: change a theme's colours (your `edits.toml`), and if
/// it is the active theme, render it again so every app picks them up.
/// Returns the keys that changed, and the switch when it re-rendered.
pub fn edit_colours(
    paths: &Paths,
    name: &str,
    edit: &edits::Edit,
) -> Result<(edits::Changes, Option<Switch>)> {
    let _lock = lock::exclusive(paths)?;
    let changed = edits::apply(paths, name, edit)?;
    let active = state::current_theme(paths)?.as_deref() == Some(name);
    let switched = if active && !changed.is_empty() {
        rerender(paths, None)?
    } else {
        None
    };
    Ok((changed, switched))
}

/// Palette's version, as `palette --version` prints it (Settings → General shows it too).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The apps an import brought configs for that aren't on this Mac, with the brew commands to
/// copy. Palette runs none of them.
pub fn import_needs(paths: &Paths, report: &sync::ImportReport) -> Vec<missing::Missing> {
    missing::missing(&report.written, |id| missing::installed(paths, id))
}

/// Apps an import was waiting for that are installed now (popup / Settings row).
pub fn arrived(paths: &Paths) -> Vec<missing::Arrived> {
    missing::arrived_with(paths, |id| missing::installed(paths, id))
}

/// "Use it": switch the app on in Palette, which adds Palette's line to the imported
/// config (backup first) and reloads it, then stop asking. Runs no other program; starting
/// SketchyBar or JankyBorders stays the person's `brew services start`.
pub fn use_arrived(paths: &Paths, id: &str) -> Result<Vec<Effect>> {
    let mut effects = set_app(paths, id, true)?.1;
    if id == "sketchybar" && targets::get("sketchybar-item").is_some() {
        effects.extend(set_app(paths, "sketchybar-item", true)?.1);
    }
    missing::answer(paths, id, false)?;
    Ok(effects)
}

/// "Not now": no popup again; the row in Settings → Apps stays.
pub fn later_arrived(paths: &Paths, id: &str) -> Result<()> {
    missing::answer(paths, id, true)
}

/// `palette import <dir>`: copy an export onto this Mac (backing up what it
/// replaces), then switch to the exported theme and wire any app that
/// isn't yet. A dry run only reports.
pub fn import(
    paths: &Paths,
    dir: &std::path::Path,
    dry_run: bool,
) -> Result<(sync::ImportReport, Option<wiring::Report>, Vec<Effect>)> {
    let _lock = if dry_run {
        None
    } else {
        Some(lock::exclusive(paths)?)
    };
    let report = sync::import(paths, dir, dry_run)?;
    if dry_run {
        return Ok((report, None, Vec::new()));
    }
    // Offer to set these up once they're installed.
    missing::remember(paths, &import_needs(paths, &report))?;
    let mut effects = Vec::new();
    if let Some(theme) = &report.theme
        && theme::load(paths, theme).is_ok()
    {
        effects = switch(paths, theme, false)?.effects;
    }
    let wired = if state::current_theme(paths)?.is_some() {
        let (wired, reloads) = init(paths, false, false)?;
        effects.extend(reloads);
        Some(wired)
    } else {
        None
    };
    Ok((report, wired, effects))
}

/// `palette next` / `prev` (`by` = 1 / -1), the bar pill's scroll and the
/// app's ‹ ›. Picks the theme *inside* the switch lock, so several quick
/// `next`s step one theme each instead of all picking the same one.
/// `cycle`: `Some` to force all themes or favourites, `None` for the setting.
pub fn step(
    paths: &Paths,
    by: isize,
    cycle: Option<favourites::Cycle>,
    dry_run: bool,
) -> Result<Switch> {
    let _lock = if dry_run {
        None
    } else {
        Some(lock::exclusive(paths)?)
    };
    let name = step_theme_in(paths, by, cycle)?;
    switch(paths, &name, dry_run)
}
