//! The bar (SketchyBar), built by Palette: `desktop/bar.toml` says which
//! pills there are, what is in each, how often they refresh and what a click
//! opens; Palette writes `~/.config/sketchybar/sketchybarrc` from it and its
//! pill scripts to `~/.config/palette/bar/`. Colours are theme colour names
//! (`C_<name>` from Palette's `sketchybar.sh`), so a theme switch recolours
//! the bar without rebuilding it.
//!
//! Palette only runs pill scripts it ships (spaces, stats, widgets, habits) or ones you
//! point it at.

use std::fs;
use std::path::PathBuf;

use anyhow::Result;

use super::Tool;
use crate::paths::Paths;
use crate::system::{self, Outcome};

mod edit;
mod icons;
mod import;
mod kinds;
pub mod live;
mod model;
pub mod presets;
pub mod recolour;
mod render;
pub mod saved;

pub use icons::{ICONS_FILE, glyphs, installed_apps, map_icons, open_apps, set_icon};
pub use import::import;
pub use kinds::{KINDS, Kind, KindId, find_kind};
pub use model::{BEAT_LINES, Bar, Item, NOWPLAYING_WIDTH, Pill, PillLook, Place};
pub use render::{SLOTS, render};

const SCRIPTS: [(&str, &str); 11] = [
    ("spaces.sh", include_str!("spaces.sh")),
    ("stats.sh", include_str!("stats.sh")),
    ("stats_feed.sh", include_str!("stats_feed.sh")),
    ("widgets.sh", include_str!("widgets.sh")),
    ("habits.sh", include_str!("habits.sh")),
    ("dispatch.sh", include_str!("dispatch.sh")),
    ("front_app.sh", include_str!("front_app.sh")),
    ("nowplaying.sh", include_str!("nowplaying.sh")),
    ("nowplaying.js", include_str!("nowplaying.js")),
    ("bluetooth.sh", include_str!("bluetooth.sh")),
    ("rings.js", include_str!("rings.js")),
];

/// The beat lines' lowest and highest heights (points) for this bar's pills: the helper's
/// `--min` and `--max`.
pub fn beat_range(bar: &Bar) -> (u32, u32) {
    (2, bar.pill.height.saturating_sub(12).max(6))
}

/// Whether the bar wants beat lines now (a now-playing item with them on, and not Performance
/// mode's "Slower bar"): Palette's app runs the helper then.
pub fn wants_beats(paths: &Paths, bar: &Bar) -> bool {
    let slower = crate::settings::load(paths)
        .map(|s| s.performance.stats_now())
        .unwrap_or(false);
    !slower
        && bar
            .pills
            .iter()
            .flat_map(|p| &p.items)
            .any(|i| i.is(KindId::Nowplaying) && i.beats)
}

pub fn scripts_dir(paths: &Paths) -> PathBuf {
    paths.root().join("bar")
}

/// The pill scripts follow the app's version: after an update the scripts in
/// `~/.config/palette/bar/` would stay as the old version wrote them until the Bar page is
/// applied again. Rewrites each one whose text differs from the one built in (or that is
/// missing), only for a bar Palette manages; no SketchyBar reload, as every script is read
/// afresh when it next runs. Written by rename, so a running script (the stats feed) keeps the
/// old file it opened and the new one is used from its next start. Returns the names rewritten.
pub fn update_scripts(paths: &Paths) -> Result<Vec<&'static str>> {
    if !super::is_managed(paths, Tool::Bar) {
        return Ok(Vec::new());
    }
    let dir = scripts_dir(paths);
    let mut updated = Vec::new();
    for (name, text) in SCRIPTS {
        let path = dir.join(name);
        if fs::read_to_string(&path).ok().as_deref() != Some(text) {
            crate::atomic::write_script(&path, text)?;
            updated.push(name);
        }
    }
    Ok(updated)
}

/// "Match the menu bar": the bar as tall as the menu bar strip (`menu`
/// points, from `system::menu_bar_height`), from the very top, pills as tall as the bar, and the
/// text about 0.42 of it (13.5 pt in a 32 pt strip; 11 to 15 pt). Still editable afterwards.
pub fn matched_to_menu_bar(bar: &Bar, menu: u32) -> Bar {
    let text = ((f64::from(menu) * 0.42 * 2.0).round() / 2.0).clamp(11.0, 15.0);
    let mut b = bar.clone();
    b.position = "top".into();
    b.height = menu;
    b.y_offset = 0;
    b.pill.height = menu;
    b.icon_size = text;
    b.label_size = text;
    b
}

/// The bar's colours as they are now, written before Palette's line (which overrides them), so
/// the bar keeps its text and pills when that line is gone (`palette init --remove`): unset, a
/// `$C_accent` is empty and SketchyBar draws it transparent. Only the
/// colours this file uses; values from the active theme's `sketchybar.sh`.
fn with_fallback_colours(paths: &Paths, rc: String) -> String {
    let Ok(theme) = std::fs::read_to_string(paths.current().join("sketchybar.sh")) else {
        return rc;
    };
    let mut used: Vec<&str> = Vec::new();
    for (i, _) in rc.match_indices("C_") {
        let before = rc[..i].chars().last();
        if !matches!(before, Some('$') | Some('{')) {
            continue;
        }
        let name_len = rc[i..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rc.len() - i);
        let name = &rc[i..i + name_len];
        if !used.contains(&name) {
            used.push(name);
        }
    }
    let lines: Vec<String> = used
        .iter()
        .filter_map(|name| {
            let value = theme
                .lines()
                .find_map(|l| l.strip_prefix(&format!("export {name}=")))?;
            Some(format!("{name}={value}"))
        })
        .collect();
    if lines.is_empty() {
        return rc;
    }
    let block = format!(
        "# The theme's colours when this file was written: used only if Palette's line below is\n\
         # gone (palette init --remove), so the text and pills don't turn invisible.\n{}\n",
        lines.join("\n")
    );
    let path_line = "export PATH=\"$PATH:/opt/homebrew/bin\"\n";
    rc.replacen(path_line, &format!("{path_line}{block}"), 1)
}

/// The font and style must exist, or SketchyBar quietly uses a system font
/// (no Nerd Font icons). Asked of macOS (a few ms); warnings, not refusals.
pub fn font_warnings(bar: &Bar) -> Vec<String> {
    let styles = system::fonts::styles(&bar.font);
    if styles.is_empty() {
        return vec![format!(
            "{} isn't installed: the bar uses a system font, without icons",
            bar.font
        )];
    }
    if !styles.contains(&bar.font_style) {
        return vec![format!(
            "{} has no {} style (it has {}): the bar uses a system font, without icons",
            bar.font,
            bar.font_style,
            styles.join(", ")
        )];
    }
    Vec::new()
}

/// A theme switch on a bar Palette manages: the colours set in place (no blank bar, no
/// restarted scripts). `None` when the bar isn't Palette's (or its file is gone): reload it.
pub fn recolour(paths: &Paths) -> Option<Outcome> {
    if !super::is_managed(paths, Tool::Bar) {
        return None;
    }
    let rc = fs::read_to_string(Tool::Bar.files(paths).remove(0)).ok()?;
    let item = fs::read_to_string(paths.current().join("sketchybar-item.sh")).ok();
    let script = recolour::script(&rc, item.as_deref());
    Some(match system::recolour_sketchybar(&script) {
        Ok(_) => Outcome::Done("colours set (no reload)".into()),
        Err(e) => Outcome::Failed(e),
    })
}

pub fn reload(_: &Paths) -> Outcome {
    if !system::is_running("sketchybar") {
        return Outcome::Skipped("not running".into());
    }
    match system::reload_sketchybar() {
        Ok(_) => Outcome::Done("reloaded".into()),
        Err(e) => Outcome::Failed(e),
    }
}

#[cfg(test)]
mod bluetooth_tests;
#[cfg(test)]
mod rings_tests;
#[cfg(test)]
mod tests;
