//! The apps Palette themes: wiring their configs (`palette init`) and switching them on and
//! off (`palette apps`).

use anyhow::{Result, bail};

use crate::{
    Effect, Outcome, Paths, current, desktop, effects, fill_missing_outputs, launcher, lock,
    render, settings, state, targets, verify, wiring,
};

/// `palette init [--remove]`: wire or unwire the configs, then reload the
/// apps that changed so the result shows straight away (never in a fake home).
pub fn init(paths: &Paths, remove: bool, dry_run: bool) -> Result<(wiring::Report, Vec<Effect>)> {
    let _lock = if dry_run {
        None
    } else {
        Some(lock::exclusive(paths)?)
    };
    if !remove && !dry_run {
        fill_missing_outputs(paths)?;
    }
    let report = wiring::run(paths, remove, dry_run)?;
    if !remove && !dry_run {
        rewrite_managed(paths, &report)?;
    }
    let mut effects = Vec::new();
    if dry_run || paths.is_fake() {
        return Ok((report, effects));
    }
    if remove && launcher::remove(paths)? {
        effects.push((
            "launcher".into(),
            Outcome::Done("app launcher entry removed".into()),
        ));
    }
    let mut ran = effects::Reloads::default();
    for target in targets::all() {
        let changed = report
            .items
            .iter()
            .any(|i| i.target == target.name && i.step.writes());
        if !changed {
            continue;
        }
        let outcome = match (remove, target.unload) {
            (true, Some(unload)) => unload(paths),
            _ => ran.run(paths, target.reload),
        };
        effects.push((target.name.to_string(), outcome));
    }
    Ok((report, effects))
}

/// Things besides apps that a theme changes, and can be switched off too.
pub const EXTRAS: [(&str, &str); 2] = [
    ("wallpaper", "the theme's wallpaper"),
    ("appearance", "macOS light/dark mode"),
];

/// One line of `palette apps` (and a toggle in the app's Settings).
#[derive(Debug, Clone)]
pub struct App {
    pub name: &'static str,
    /// Where Settings lists it (wallpaper and light/dark sit with the desktop).
    pub group: targets::Group,
    pub on: bool,
    pub installed: bool,
    pub wired: bool,
    /// For wallpaper/appearance: what it is. For apps: how it's hooked up.
    pub detail: String,
}

/// Every app and extra, with whether Palette themes it.
pub fn apps(paths: &Paths) -> Result<Vec<App>> {
    let settings = settings::load(paths)?;
    let mut out: Vec<App> = targets::all()
        .map(|t| {
            let installed = (t.installed)(paths);
            let wired = wiring::is_wired(paths, t);
            let detail = match (&t.wiring, installed, wired) {
                (wiring::Wiring::Shell, true, true) => "through shell.sh",
                (wiring::Wiring::Direct, true, _) => "applied on every switch",
                (wiring::Wiring::Direct, false, _) => "not installed",
                (_, _, true) => "wired",
                (_, false, false) => "not installed",
                (_, true, false) if !wiring::has_config(paths, t) => "no config file",
                (_, true, false) => "not wired yet: `palette init`",
            };
            App {
                name: t.name,
                group: t.group,
                on: settings.is_on(t.name),
                installed,
                wired,
                detail: detail.into(),
            }
        })
        .collect();
    out.extend(EXTRAS.iter().map(|(name, what)| App {
        name,
        group: targets::Group::Desktop,
        on: settings.is_on(name),
        installed: true,
        wired: true,
        detail: (*what).into(),
    }));
    Ok(out)
}

/// After wiring added Palette's lines to a bar or borders config that Palette manages (a
/// desktop page), write that file again from its settings, so the lines sit where the page puts
/// them. Appended at the end instead, the theme pill's line came after the block that colours
/// and places the pill: a grey pill in the wrong place. The reload follows with the app's.
fn rewrite_managed(paths: &Paths, report: &wiring::Report) -> Result<()> {
    let wrote = |names: &[&str]| {
        report
            .items
            .iter()
            .any(|i| names.contains(&i.target) && i.step.writes())
    };
    if wrote(&["sketchybar", "sketchybar-item"]) {
        desktop::rewrite(paths, desktop::Tool::Bar, false)?;
    }
    if wrote(&["borders"]) {
        desktop::rewrite(paths, desktop::Tool::Borders, false)?;
    }
    Ok(())
}

/// `palette apps on|off <app>`: remember the choice, then wire or unwire
/// just that app (backing up first) and reload it, so the change shows
/// straight away. Switching off puts the app's own look back.
pub fn set_app(paths: &Paths, name: &str, on: bool) -> Result<(wiring::Report, Vec<Effect>)> {
    let target = targets::get(name);
    if target.is_none() && !EXTRAS.iter().any(|(n, _)| *n == name) {
        let mut names: Vec<&str> = targets::all().map(|t| t.name).collect();
        names.extend(EXTRAS.iter().map(|(n, _)| *n));
        bail!("no app named `{name}`. Choose from: {}", names.join(", "));
    }
    let _lock = lock::exclusive(paths)?;
    settings::update(paths, |s| {
        if on {
            s.off.remove(name);
        } else {
            s.off.insert(name.to_string());
        }
        Ok(())
    })?;

    let empty = wiring::Report {
        items: Vec::new(),
        backup: None,
    };
    let Some(target) = target else {
        return Ok((empty, Vec::new())); // wallpaper/appearance: applies from the next switch
    };
    fill_missing_outputs(paths)?;
    // shell.sh lists only switched-on tools: rewrite it in place.
    if state::current_theme(paths)?.is_some()
        && let Some(shell) = targets::get("shell")
        && shell.output.is_some()
    {
        let theme = current(paths)?;
        if let Some(file) = render::render(&theme, paths)?
            .into_iter()
            .find(|f| f.name == "shell.sh")
        {
            state::replace_file(paths, &file)?;
        }
    }
    let report = wiring::run_for(paths, &[target], !on, false)?;
    if on {
        rewrite_managed(paths, &report)?;
    }
    let mut effects = Vec::new();
    // An app Palette sets with a command (`Wiring::Direct`: Rex, Konsole) has no config
    // line to write, so nothing in the report says it changed: run it anyway, so switching
    // it off gives the app's own look back and switching it on applies the theme.
    let direct = matches!(target.wiring, wiring::Wiring::Direct);
    if !paths.is_fake() && (direct || report.items.iter().any(|i| i.step.writes())) {
        let outcome = match (on, target.unload) {
            (false, Some(unload)) => unload(paths),
            _ => (target.reload)(paths),
        };
        effects.push((target.name.to_string(), outcome));
    }
    Ok((report, effects))
}

/// Apps that take a new theme only while they run (through their own CLI), by the name macOS
/// gives them when they start, and their target. A switch made while one was closed leaves it
/// with the older theme until it is told again: [`catch_up`].
pub const TOLD_WHILE_RUNNING: [(&str, &str); 3] =
    [("Orca", "orca"), ("Rex", "rex"), ("Rex Beta", "rex")];

/// `app` (macOS's name for it) has just started: if it is one of [`TOLD_WHILE_RUNNING`], on
/// and wired, and holds an older theme than the current one (its `palette verify` read-back
/// fails), send it the current one. An app that has just started may not answer yet, so this
/// tries for up to `tries` × `wait`. `None` when there was nothing to do.
pub fn catch_up(
    paths: &Paths,
    app: &str,
    tries: u32,
    wait: std::time::Duration,
) -> Option<Outcome> {
    let (_, name) = TOLD_WHILE_RUNNING.iter().find(|(a, _)| *a == app)?;
    let target = targets::get(name)?;
    let mut last = None;
    for attempt in 0..tries.max(1) {
        if attempt > 0 {
            std::thread::sleep(wait);
        }
        // Off, not wired, no theme yet: the read-back has no row, nothing to catch up.
        let row = verify::run(paths, Some(name)).ok()?.into_iter().next()?;
        match row.outcome {
            Outcome::Done(_) | Outcome::Unchanged(_) => return last,
            Outcome::Skipped(ref why) if why == effects::OFF || why.starts_with("not wired") => {
                return None;
            }
            // Behind, or not answering yet ("not running" while it starts up): send it again.
            _ => last = Some((target.reload)(paths)),
        }
    }
    last
}
