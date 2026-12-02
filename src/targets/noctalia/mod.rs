//! Noctalia (v5), the desktop shell on niri: its bar, panels and launcher
//! colours from a generated palette. Noctalia reads custom palettes from
//! `~/.config/noctalia/palettes/<name>.json`, so on every switch Palette
//! copies its file there as `Palette.json` (its own file) and selects it with
//! `noctalia msg color-scheme-set custom Palette`. The theme goes into both
//! the `dark` and `light` halves; light/dark itself is `noctalia msg
//! theme-mode-set` (`system::set_dark_mode`), the wallpaper `wallpaper-set`.
//! The scheme you had before (`noctalia msg color-scheme-get`, e.g.
//! `wallpaper m3-fruit-salad`) is remembered and put back when Palette stops
//! theming Noctalia.
//!
//! Noctalia can also theme apps itself (its templates). Palette themes the
//! same apps on every desktop; switch off Noctalia's template for any app
//! Palette themes, or `palette apps off <app>` to leave it to Noctalia.

use std::fs;
use std::path::PathBuf;

use super::{BASE, Output, Platforms, Target, keep_previous, kept_previous};
use crate::paths::Paths;
use crate::system::{self, Outcome};
use crate::wiring::Wiring;

pub const TARGET: Target = Target {
    name: "noctalia",
    group: super::Group::Desktop,
    output: Some(Output {
        file: "noctalia.json",
        template: include_str!("template.json"),
        overridable: false,
        finish: None,
    }),
    wiring: Wiring::Direct,
    installed: |_| super::has_program("noctalia"),
    reload,
    unload: Some(unload),
    platforms: Platforms::Linux,
    ..BASE
};

/// The palette's name in Noctalia (and its file name).
const NAME: &str = "Palette";

fn reload(paths: &Paths) -> Outcome {
    if !system::is_running("noctalia") {
        return Outcome::Skipped("not running".into());
    }
    let palettes = paths.config_home().join("noctalia/palettes");
    let copied = fs::create_dir_all(&palettes).and_then(|()| {
        fs::copy(
            paths.current().join("noctalia.json"),
            palettes.join(format!("{NAME}.json")),
        )
    });
    if let Err(e) = copied {
        return Outcome::Failed(format!("copying the palette: {e}"));
    }
    if let Err(e) = remember_previous(paths) {
        return Outcome::Failed(format!("remembering your scheme: {e}"));
    }
    match system::run_desktop("noctalia", &["msg", "color-scheme-set", "custom", NAME]) {
        Ok(_) => Outcome::Done("palette applied".into()),
        Err(e) => Outcome::Failed(e),
    }
}

/// Where the scheme you had before Palette is remembered.
fn previous_file(paths: &Paths) -> PathBuf {
    paths.root().join("noctalia-previous-scheme")
}

/// Keep the scheme in use unless it is already Palette's.
fn remember_previous(paths: &Paths) -> Result<(), String> {
    let Ok(current) = system::run_desktop("noctalia", &["msg", "color-scheme-get"]) else {
        return Ok(());
    };
    remember_scheme(paths, current.trim())
}

fn remember_scheme(paths: &Paths, current: &str) -> Result<(), String> {
    if current.is_empty() || current == format!("custom {NAME}") {
        return Ok(());
    }
    keep_previous(&previous_file(paths), current)
}

/// Back to the scheme you had (Noctalia's own if Palette never saw one).
fn unload(paths: &Paths) -> Outcome {
    if !system::is_running("noctalia") {
        return Outcome::Skipped("not running".into());
    }
    let previous = match kept_previous(&previous_file(paths)) {
        Ok(kept) => kept.unwrap_or_else(|| "builtin Noctalia".into()),
        Err(e) => return Outcome::Failed(e),
    };
    let mut args = vec!["msg", "color-scheme-set"];
    args.extend(previous.split_whitespace());
    match system::run_desktop("noctalia", &args) {
        Ok(_) => Outcome::Done(format!("back to {previous}")),
        Err(e) => Outcome::Failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_scheme_is_kept_and_an_old_file_is_honoured() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(home.path());
        remember_scheme(&paths, "custom Palette").unwrap();
        assert!(!previous_file(&paths).exists());
        remember_scheme(&paths, "wallpaper m3-fruit-salad").unwrap();
        assert_eq!(
            kept_previous(&previous_file(&paths)).unwrap().as_deref(),
            Some("wallpaper m3-fruit-salad")
        );
        // What 1.3.0 wrote: the scheme as `color-scheme-get` printed it.
        fs::write(previous_file(&paths), "builtin Noctalia").unwrap();
        assert_eq!(
            kept_previous(&previous_file(&paths)).unwrap().as_deref(),
            Some("builtin Noctalia")
        );
        fs::remove_file(previous_file(&paths)).unwrap();
        fs::create_dir(previous_file(&paths)).unwrap();
        assert!(remember_scheme(&paths, "wallpaper x").is_err());
    }
}
