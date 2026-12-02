//! Zed loads every `*.json` theme family in `~/.config/zed/themes/` and
//! watches that folder. So `init` copies Palette's file there as
//! `palette.json` and sets `"theme": "Palette"` (or "Palette Glass" /
//! "Palette Clear", the glass setting) in settings.json; each switch copies the new file over it and Zed restyles
//! live. A copy, not a link: Zed's watcher sees changes inside its own folder,
//! not to the target of a link that points elsewhere.
//!
//! settings.json is JSON with comments and `theme` may be a nested object
//! (`{"mode", "light", "dark"}`), so the whole value is swapped: the user's
//! own text (comments included) is what `init --remove` puts back.
//!
//! Glass (`palette zed`): the file always holds three themes with the same
//! colours, one per window kind (opaque, blurred, transparent). Zed applies a
//! window's blur only when its *settings* change (or a window opens), never on
//! a theme file reload, so changing glass re-points `theme` ([`select`]).
//! Strength is only colour alpha, which a file reload does pick up.

use std::fs;
use std::path::PathBuf;

use super::{BASE, Note, Output, Platforms, Target};
use crate::paths::Paths;
use crate::settings::Glass;
use crate::system::Outcome;
use crate::wiring::{Setting, Wiring};

pub const TARGET: Target = Target {
    name: "zed",
    group: super::Group::Editor,
    output: Some(Output {
        file: "zed.json",
        template: include_str!("template.json"),
        overridable: true,
        finish: None,
    }),
    wiring: Wiring::Setting(Setting {
        configs,
        per_file: false,
        value,
        read,
        write,
        prepare: Some(prepare),
        create: false,
    }),
    installed: |paths| {
        super::has_app(paths, "Zed.app")
            || super::has_app(paths, "Zed Preview.app")
            || super::has_program("zed")
    },
    reload,
    unload: Some(|_| Outcome::Done("switches back by itself".into())),
    doctor,
    verify: |paths, _| {
        Some(crate::verify::same_file(
            &theme_file(paths),
            &paths.current().join("zed.json"),
            "Zed's copy (themes/palette.json)",
        ))
    },
    platforms: Platforms::Mac,
    ..BASE
};

/// The `theme` value while wired, as JSON text: one theme in every mode, as
/// Palette's own light/dark decides the look.
fn value(paths: &Paths) -> String {
    let glass = crate::settings::load(paths)
        .unwrap_or_default()
        .zed_glass_now();
    quoted(glass.theme_name())
}

fn quoted(name: &str) -> String {
    format!("\"{name}\"")
}

/// Is `theme` (as JSON text) one of Palette's three?
fn is_palette_value(text: &str) -> bool {
    Glass::ALL.iter().any(|g| text == quoted(g.theme_name()))
}

/// After the glass setting changed: point settings.json at the matching
/// theme, if it is set to one of Palette's (backed up first, like `init`).
/// Returns whether it changed the file.
pub fn select(paths: &Paths) -> anyhow::Result<bool> {
    let Some(path) = configs(paths).into_iter().find(|p| p.is_file()) else {
        return Ok(false);
    };
    let text = fs::read_to_string(&path)?;
    let want = value(paths);
    match read(&text) {
        Some(now) if is_palette_value(&now) && now != want => {
            // The file first: the switch before this skipped the copy (settings.json
            // still named the old kind, so Zed didn't count as wired), and pointing Zed
            // at a theme its copy lacks makes it fall back to its default.
            install(paths).map_err(anyhow::Error::msg)?;
            crate::wiring::change_in_place(paths, &path, &write(&text, Some(&want)))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Zed's folder on macOS (`~/.config/zed`, not `$XDG_CONFIG_HOME`).
fn dir(paths: &Paths) -> PathBuf {
    paths.home().join(".config/zed")
}

fn configs(paths: &Paths) -> Vec<PathBuf> {
    vec![dir(paths).join("settings.json")]
}

/// `~/.config/zed/themes/palette.json`, the copy Zed loads.
fn theme_file(paths: &Paths) -> PathBuf {
    dir(paths).join("themes/palette.json")
}

/// A theme file Palette wrote (or an earlier stopgap script that used the same
/// name and author), so safe to replace.
fn is_ours(text: &str) -> bool {
    text.contains("\"name\": \"Palette\"") && text.contains("\"author\": \"Palette")
}

/// Copy the generated theme into Zed's folder: temp file + rename inside the
/// folder, so Zed never reads half a file. Refuses to replace a user's own
/// `palette.json`.
fn install(paths: &Paths) -> Result<(), String> {
    let theme = fs::read(paths.current().join("zed.json"))
        .map_err(|e| format!("set a theme first ({e})"))?;
    let file = theme_file(paths);
    if let Ok(existing) = fs::read_to_string(&file)
        && !is_ours(&existing)
    {
        return Err(format!(
            "{} already exists and isn't Palette's; rename it, then run `palette init` again",
            file.display()
        ));
    }
    crate::atomic::write(&file, theme).map_err(|e| format!("{e:#}"))
}

/// Before `theme` is set: put the theme file in place. After it is restored
/// (`remove`): delete it, if it is still Palette's.
fn prepare(paths: &Paths, remove: bool) -> Result<String, String> {
    let file = theme_file(paths);
    if remove {
        return match fs::read_to_string(&file) {
            Ok(t) if is_ours(&t) => {
                fs::remove_file(&file).map_err(|e| e.to_string())?;
                Ok("removed themes/palette.json".into())
            }
            Ok(_) => Ok("left your own themes/palette.json".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Ok("no themes/palette.json to remove".into())
            }
            Err(e) => Err(format!("reading {}: {e}", file.display())),
        };
    }
    install(paths)?;
    Ok("copied Palette's theme to themes/palette.json".into())
}

fn reload(paths: &Paths) -> Outcome {
    match install(paths) {
        Ok(()) => Outcome::Done("updated (Zed restyles by itself)".into()),
        Err(e) => Outcome::Failed(e),
    }
}

fn doctor(paths: &Paths) -> Vec<Note> {
    // Picked in Zed's own theme picker: another of Palette's three. Palette then
    // doesn't count Zed as wired, so switches would stop reaching it.
    let named = configs(paths)
        .first()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| read(&t));
    if let Some(named) = named.filter(|n| is_palette_value(n) && *n != value(paths)) {
        let glass = crate::settings::load(paths)
            .unwrap_or_default()
            .zed_glass_now();
        return vec![Note::fix(format!(
            "Zed is set to {named} but Palette's glass is {}: run `palette zed {}` \
             (or pick that kind in Settings → Apps → Zed)",
            glass.as_str(),
            glass.as_str()
        ))];
    }
    let wired = crate::wiring::is_wired(paths, &TARGET);
    if wired && !fs::read_to_string(theme_file(paths)).is_ok_and(|t| is_ours(&t)) {
        return vec![Note::fix(
            "theme is set to Palette but themes/palette.json is missing: run `palette refresh`",
        )];
    }
    Vec::new()
}

// ---------------------------------------------------------------- settings.json

fn read(text: &str) -> Option<String> {
    crate::jsonc::read(text, "theme")
}

/// Swap the value (`Some`, JSON text), add the setting at the top, or
/// (`None`) delete the line Palette added.
fn write(text: &str, value: Option<&str>) -> String {
    crate::jsonc::write(text, "theme", value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_says_what_it_did_with_the_theme_file() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(home.path());
        let file = theme_file(&paths);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{\"name\": \"mine\"}").unwrap();
        let said = prepare(&paths, true).unwrap();
        assert!(said.contains("left your own"), "{said}");
        assert!(file.is_file());
        fs::write(&file, "{\"name\": \"Palette\", \"author\": \"Palette\"}").unwrap();
        assert!(prepare(&paths, true).unwrap().starts_with("removed"));
        assert!(!file.exists());
    }

    const SETTINGS: &str = r#"{
    // Theme ---------- (a "theme": in a comment)
    "theme": {
        "mode": "dark", // follows macOS
        "light": "One Light",
        "dark": "Palette Glass",
    },
    "languages": { "Python": { "theme": "nested, not ours" } },
    "url": "http://x//y",
    "buffer_font_size": 14,
}
"#;

    #[test]
    fn swaps_a_nested_theme_and_puts_it_back_with_its_comments() {
        let before = read(SETTINGS).unwrap();
        assert!(before.starts_with('{') && before.contains("// follows macOS"));
        let wired = write(SETTINGS, Some("\"Palette\""));
        assert!(
            wired.contains("    \"theme\": \"Palette\",\n    \"languages\""),
            "{wired}"
        );
        assert_eq!(read(&wired).as_deref(), Some("\"Palette\""));
        assert_eq!(write(&wired, Some(&before)), SETTINGS);
    }

    #[test]
    fn plain_string_theme() {
        let text = "{\n  \"theme\": \"One Dark\" /* mine */,\n  \"x\": 1\n}";
        assert_eq!(read(text).as_deref(), Some("\"One Dark\""));
        let wired = write(text, Some("\"Palette\""));
        assert_eq!(
            wired,
            "{\n  \"theme\": \"Palette\" /* mine */,\n  \"x\": 1\n}"
        );
    }

    #[test]
    fn adds_and_deletes_a_missing_setting() {
        let src = "{\n    // mine\n    \"vim_mode\": false\n}\n";
        assert_eq!(read(src), None);
        let wired = write(src, Some("\"Palette\""));
        assert_eq!(read(&wired).as_deref(), Some("\"Palette\""));
        assert_eq!(write(&wired, None), src);

        let empty = write("{}", Some("\"Palette\""));
        assert_eq!(empty, "{\n    \"theme\": \"Palette\"}");
        assert_eq!(read(&empty).as_deref(), Some("\"Palette\""));
        assert_eq!(
            read(&write("{\n  // only a comment\n}", Some("\"Palette\""))).as_deref(),
            Some("\"Palette\"")
        );
    }

    #[test]
    fn a_nested_theme_key_is_not_the_setting() {
        let text = "{ \"languages\": { \"theme\": \"x\" }, \"a\": [1, {\"theme\": 2}] }";
        assert_eq!(read(text), None);
    }

    #[test]
    fn install_copies_replaces_its_own_and_refuses_others() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(tmp.path());
        assert!(install(&paths).unwrap_err().contains("set a theme first"));
        let gen_file = paths.current().join("zed.json");
        fs::create_dir_all(gen_file.parent().unwrap()).unwrap();
        let theme =
            |t: &str| format!("{{\n  \"name\": \"Palette\",\n  \"author\": \"Palette: {t}\"\n}}\n");
        fs::write(&gen_file, theme("one")).unwrap();
        install(&paths).unwrap();
        fs::write(&gen_file, theme("two")).unwrap();
        assert!(matches!(reload(&paths), Outcome::Done(_)));
        assert_eq!(
            fs::read_to_string(theme_file(&paths)).unwrap(),
            theme("two")
        );
        assert!(
            !theme_file(&paths)
                .with_file_name(".palette.json.partial")
                .exists()
        );

        fs::write(theme_file(&paths), "{\"name\": \"Mine\"}").unwrap();
        assert!(matches!(reload(&paths), Outcome::Failed(_)));
        assert_eq!(
            fs::read_to_string(theme_file(&paths)).unwrap(),
            "{\"name\": \"Mine\"}"
        );
        prepare(&paths, true).unwrap();
        assert!(
            theme_file(&paths).exists(),
            "a user's file is never deleted"
        );
    }

    #[test]
    fn recognises_its_own_file_and_the_stopgap() {
        let ours =
            "{\n  \"name\": \"Palette\",\n  \"author\": \"Palette: tokyo-night (generated)\"";
        let stopgap = "{\n  \"name\": \"Palette\",\n  \"author\": \"Palette (generated by port_palette_to_zed.py)\"";
        assert!(is_ours(ours) && is_ours(stopgap));
        assert!(!is_ours(
            "{\n  \"name\": \"My Theme\",\n  \"author\": \"me\""
        ));
    }
}
