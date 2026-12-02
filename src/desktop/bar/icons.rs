//! Your app icons: the ones you chose (`Bar::icons`), and what the icon font and the Mac offer.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Result, bail};

use super::model::Bar;
use crate::desktop::{self, Tool, sh_quote};
use crate::paths::Paths;
use crate::system;

/// Your icons, sourced by `spaces.sh` and `front_app.sh`. Its own file, not in
/// the scripts, so the scripts stay the same for everyone.
pub const ICONS_FILE: &str = "icons.sh";

/// `user_icon <app>` sets `icon_result` when you chose an icon for that app.
pub(super) fn icons_script(icons: &BTreeMap<String, String>) -> String {
    let mut out = String::from(
        "# Palette: your app icons (Bar page → App icons, `palette desktop bar icon`). Generated:\n\
         # edits are overwritten. Sourced by spaces.sh and front_app.sh; wins over the icon map.\n\
         user_icon() {\n  case \"$1\" in\n",
    );
    for (app, glyph) in icons {
        out.push_str(&format!(
            "    {}) icon_result={} ;;\n",
            sh_quote(app),
            sh_quote(glyph)
        ));
    }
    out.push_str("  esac\n}\n");
    out
}

/// An app name and its icon must be safe inside the generated shell file and short enough
/// to fit a workspace pill: a glyph name (`:ollama:`) or up to 4 characters.
pub(super) fn check_icon(app: &str, glyph: &str) -> Result<()> {
    if app.trim().is_empty() || app.chars().any(char::is_control) || app.chars().count() > 60 {
        bail!("an app name is 1 to 60 characters on one line");
    }
    let is_name = glyph.len() > 2
        && glyph.starts_with(':')
        && glyph.ends_with(':')
        && glyph[1..glyph.len() - 1]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let short = !glyph.is_empty()
        && glyph.chars().count() <= 4
        && !glyph
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "$`\\'\"".contains(c));
    if !(is_name || short) {
        bail!(
            "an icon is a glyph name like :ollama: (from the icon font) or up to 4 characters \
             (no spaces, quotes, $, ` or \\)"
        );
    }
    Ok(())
}

/// Choose `app`'s icon on the bar, or (`None`) give it back to the icon map. Saved in
/// `bar.toml` and applied like any bar change. The app name is AeroSpace's (`palette desktop
/// bar icons` lists the apps open now).
pub fn set_icon(paths: &Paths, app: &str, glyph: Option<&str>) -> Result<desktop::Applied> {
    if !desktop::is_managed(paths, Tool::Bar) {
        bail!("app icons are for a bar Palette manages: palette desktop bar manage");
    }
    let mut bar: Bar = desktop::get(paths, Tool::Bar)?.try_into()?;
    match glyph.map(str::trim) {
        Some(g) => {
            check_icon(app, g)?;
            bar.icons.insert(app.to_string(), g.to_string());
        }
        None => {
            bar.icons.remove(app);
        }
    }
    desktop::set(paths, Tool::Bar, toml::Value::try_from(&bar)?)
}

/// The glyph names the icon font's map knows (`:ollama:` …), sorted, plus Palette's own
/// fallbacks; empty when the map isn't installed (`~/.config/sketchybar/helpers/icon_map.sh`).
pub fn glyphs(paths: &Paths) -> Vec<String> {
    let map = paths.config_home().join("sketchybar/helpers/icon_map.sh");
    let Ok(text) = fs::read_to_string(map) else {
        return Vec::new();
    };
    let mut out: Vec<String> = text
        .split("icon_result=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|g| g.len() > 2 && g.starts_with(':') && g.ends_with(':'))
        .map(String::from)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Apps with a window now (AeroSpace's names), to choose icons for. Empty without AeroSpace.
pub fn open_apps(paths: &Paths) -> Vec<String> {
    if paths.is_fake() {
        return Vec::new();
    }
    let mut apps: Vec<String> = system::run(
        "aerospace",
        &["list-windows", "--all", "--format", "%{app-name}"],
    )
    .unwrap_or_default()
    .lines()
    .map(|l| l.trim().to_string())
    .filter(|l| !l.is_empty())
    .collect();
    apps.sort();
    apps.dedup();
    apps
}

/// Apps installed on this Mac, by the name AeroSpace shows (the `.app` folder's name), for
/// giving an icon to an app that isn't open now. Empty in a fake home.
pub fn installed_apps(paths: &Paths) -> Vec<String> {
    if paths.is_fake() {
        return Vec::new();
    }
    let mut dirs = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    dirs.push(paths.home().join("Applications"));
    let mut apps: Vec<String> = dirs
        .iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".app")
                .map(String::from)
        })
        .collect();
    apps.sort_by_key(|a| a.to_lowercase());
    apps.dedup();
    apps
}

/// What the icon font's map gives each app (`:zed:`, or its catch-all `:default:`), asked of
/// the map itself in one `bash` run, so patterns like `"Adobe Bridge"*` match as on the bar.
/// Empty when the map isn't installed.
pub fn map_icons(paths: &Paths, apps: &[String]) -> BTreeMap<String, String> {
    let map = paths.config_home().join("sketchybar/helpers/icon_map.sh");
    if apps.is_empty() || !map.is_file() {
        return BTreeMap::new();
    }
    // Sourcing the map defines `__icon_map`. The arguments are cleared first: a sourced file
    // sees the caller's `"$@"`, and the map maps its arguments when run on its own.
    let script = r#"map="$1"; shift; apps=("$@"); set --; source "$map" >/dev/null 2>&1
for app in "${apps[@]}"; do icon_result=""; __icon_map "$app"; printf '%s\t%s\n' "$app" "$icon_result"; done"#;
    let map = map.to_string_lossy();
    let mut args = vec!["-c", script, "palette", map.as_ref()];
    args.extend(apps.iter().map(String::as_str));
    system::run("bash", &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(_, g)| !g.is_empty())
        .map(|(a, g)| (a.to_string(), g.to_string()))
        .collect()
}
