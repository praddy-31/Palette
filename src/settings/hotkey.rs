use anyhow::{Result, bail};
use toml::{Table, Value};

use super::flag;

/// Opens the quick switcher until `palette hotkey` changes it.
pub const DEFAULT_HOTKEY: &str = "alt+shift+t";

const MODIFIERS: [(&str, &[&str]); 4] = [
    ("ctrl", &["ctrl", "control"]),
    ("alt", &["alt", "option", "opt"]),
    ("shift", &["shift"]),
    ("cmd", &["cmd", "command", "super", "meta"]),
];

/// `Option-Shift-T`, `alt+shift+t`, `shift + alt + T` → `alt+shift+t`.
/// At least one modifier and exactly one key: a letter, digit, F1–F20,
/// `space`, or an arrow.
pub fn normalise_hotkey(input: &str) -> Result<String> {
    let parts: Vec<String> = input
        .split(['+', '-'])
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    let mut mods = Vec::new();
    let mut key = None;
    for part in &parts {
        match MODIFIERS
            .iter()
            .find(|(_, names)| names.contains(&part.as_str()))
        {
            Some((name, _)) if !mods.contains(name) => mods.push(*name),
            Some(_) => bail!("`{input}`: {part} appears twice"),
            None if key.is_none() => key = Some(part.clone()),
            None => bail!("`{input}`: only one key besides the modifiers"),
        }
    }
    let Some(key) = key else {
        bail!("`{input}`: needs a key, e.g. alt+shift+t");
    };
    let valid_key = (key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()))
        || ["space", "up", "down", "left", "right", "tab", "enter"].contains(&key.as_str())
        || key
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=20).contains(&n));
    if !valid_key {
        bail!(
            "`{input}`: `{key}` isn't a key Palette can bind (letters, digits, F1-F20, space, arrows)"
        );
    }
    if mods.is_empty() {
        bail!("`{input}`: needs at least one modifier (alt, shift, ctrl, cmd)");
    }
    mods.sort_by_key(|m| MODIFIERS.iter().position(|(n, _)| n == m));
    Ok(format!("{}+{key}", mods.join("+")))
}

/// The hotkey, and whether the welcome tour has been seen.
pub(super) fn read(t: &Table) -> Result<(String, bool)> {
    let hotkey = match t.get("hotkey").and_then(Value::as_str) {
        Some(h) => normalise_hotkey(h)?,
        None => DEFAULT_HOTKEY.into(),
    };
    Ok((hotkey, flag(Some(t), "welcomed", false)))
}

/// The top of the file.
pub(super) fn write(hotkey: &str, welcomed: bool) -> String {
    format!(
        "# Palette settings (edit freely; `palette hotkey` and `palette apps` change them)\n\
         hotkey = \"{hotkey}\"\n\
         welcomed = {welcomed}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys() {
        assert_eq!(normalise_hotkey("Option-Shift-T").unwrap(), "alt+shift+t");
        assert_eq!(normalise_hotkey("shift + alt + T").unwrap(), "alt+shift+t");
        assert_eq!(
            normalise_hotkey("cmd+ctrl+space").unwrap(),
            "ctrl+cmd+space"
        );
        assert_eq!(normalise_hotkey("alt+f12").unwrap(), "alt+f12");
        assert!(normalise_hotkey("t").is_err());
        assert!(normalise_hotkey("alt+shift").is_err());
        assert!(normalise_hotkey("alt+a+b").is_err());
        assert!(normalise_hotkey("alt+alt+t").is_err());
        assert!(normalise_hotkey("alt+é").is_err());
    }
}
