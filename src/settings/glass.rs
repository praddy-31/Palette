use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use toml::{Table, Value};

use super::{key, section};

/// Zed's window: solid, or see-through with or without blur. Each is its own
/// theme name in Zed (`theme_name`), because Zed only re-applies the window's
/// blur when its settings change, not when a theme file reloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glass {
    Off,
    Blurred,
    Clear,
}

impl Glass {
    pub const ALL: [Glass; 3] = [Glass::Off, Glass::Blurred, Glass::Clear];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Blurred => "blurred",
            Self::Clear => "clear",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "solid" | "none" => Ok(Self::Off),
            "blurred" | "blur" | "on" => Ok(Self::Blurred),
            "clear" | "transparent" => Ok(Self::Clear),
            other => bail!("glass is off, blurred or clear (not `{other}`)"),
        }
    }

    /// The theme in Palette's Zed file that has this window.
    pub fn theme_name(self) -> &'static str {
        match self {
            Self::Off => "Palette",
            Self::Blurred => "Palette Glass",
            Self::Clear => "Palette Clear",
        }
    }
}

/// The apps with a window glass control (`palette glass`): the terminals, and Dispatch and
/// EasyPlots and the Habit Tracker (which read it from their colours files), and Palette's
/// own picker and quick switcher (the app reads it when it opens them).
pub const GLASS_APPS: [&str; 9] = [
    "ghostty",
    "kitty",
    "alacritty",
    "wezterm",
    "dispatch",
    "easyplots",
    "habit-tracker",
    "palette",
    "herdr-app",
];

/// A terminal window's look. `Own` writes nothing, so the app's own config
/// decides (the default: people often set opacity there already). The two
/// Liquid kinds are macOS 26's native glass, which only Ghostty offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermGlass {
    Own,
    Solid,
    Blurred,
    Clear,
    LiquidGlass,
    LiquidClear,
}

impl TermGlass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Solid => "solid",
            Self::Blurred => "blurred",
            Self::Clear => "clear",
            Self::LiquidGlass => "liquid-glass",
            Self::LiquidClear => "liquid-clear",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "own" | "yours" | "default" | "leave" => Ok(Self::Own),
            "solid" | "off" | "none" => Ok(Self::Solid),
            "blurred" | "blur" | "on" => Ok(Self::Blurred),
            "clear" | "transparent" => Ok(Self::Clear),
            "liquid-glass" | "liquid" | "macos-glass-regular" => Ok(Self::LiquidGlass),
            "liquid-clear" | "macos-glass-clear" => Ok(Self::LiquidClear),
            other => bail!(
                "glass is own, solid, blurred, clear, liquid-glass or liquid-clear (not `{other}`)"
            ),
        }
    }

    /// The kinds `app` offers (Liquid only in Ghostty).
    pub fn kinds(app: &str) -> &'static [TermGlass] {
        use TermGlass::*;
        if app == "ghostty" {
            &[Own, Solid, Blurred, Clear, LiquidGlass, LiquidClear]
        } else if app == "palette" {
            // Palette's windows have no config of their own to leave it to.
            &[Solid, Blurred, Clear]
        } else if app == "herdr-app" {
            // See-through colours in Palette's theme file; the frost is your layout's own
            // `"window_blur": true`, so no Blurred kind here.
            &[Own, Solid, Clear]
        } else {
            &[Own, Solid, Blurred, Clear]
        }
    }
}

/// One terminal's glass: the kind, how see-through (0 solid, 100 fully
/// clear) and how strong the blur is (0-100, used by `Blurred` only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowGlass {
    pub kind: TermGlass,
    pub strength: u8,
    pub blur: u8,
}

impl Default for WindowGlass {
    /// Strength 20 keeps text easy to read; blur 20 is Ghostty's own default.
    fn default() -> Self {
        Self {
            kind: TermGlass::Own,
            strength: 20,
            blur: 20,
        }
    }
}

fn percent(t: &Table, key: &str, or: u8) -> u8 {
    t.get(key)
        .and_then(Value::as_integer)
        .map_or(or, |n| n.clamp(0, 100) as u8)
}

pub(super) fn read_zed(t: &Table) -> Result<(Glass, u8)> {
    let Some(zed) = section(t, "zed") else {
        return Ok((Glass::Blurred, 50));
    };
    let glass = match zed.get("glass").and_then(Value::as_str) {
        Some(s) => Glass::parse(s).context("settings.toml: zed.glass")?,
        None => Glass::Blurred,
    };
    Ok((glass, percent(zed, "strength", 50)))
}

pub(super) fn write_zed(glass: Glass, strength: u8) -> String {
    format!(
        "\n# Zed window (`palette zed`): glass \"off\", \"blurred\" or \"clear\"; strength 0-100 (how see-through)\n\
         [zed]\nglass = \"{}\"\nstrength = {strength}\n",
        glass.as_str()
    )
}

/// `[glass.<app>]` tables; unknown apps are ignored, a bad kind is an error.
pub(super) fn read(t: &Table) -> Result<BTreeMap<String, WindowGlass>> {
    let mut out = BTreeMap::new();
    let glass = section(t, "glass");
    for app in GLASS_APPS {
        let Some(t) = glass.and_then(|g| section(g, app)) else {
            continue;
        };
        let base = WindowGlass::default();
        let kind = match t.get("kind").and_then(Value::as_str) {
            Some(k) => {
                TermGlass::parse(k).with_context(|| format!("settings.toml: glass.{app}.kind"))?
            }
            None => base.kind,
        };
        out.insert(
            app.to_string(),
            WindowGlass {
                kind,
                strength: percent(t, "strength", base.strength),
                blur: percent(t, "blur", base.blur),
            },
        );
    }
    Ok(out)
}

pub(super) fn write(glass: &BTreeMap<String, WindowGlass>) -> String {
    if glass.is_empty() {
        return String::new();
    }
    let mut text = String::from(
        "\n# Windows (`palette glass`: terminals, Dispatch, EasyPlots, Habit Tracker): kind \"own\" (the app decides), \"solid\",\n\
         # \"blurred\", \"clear\" (Ghostty also \"liquid-glass\", \"liquid-clear\");\n\
         # strength 0-100 (how see-through), blur 0-100\n",
    );
    for (app, g) in glass {
        text.push_str(&format!(
            "[glass.{}]\nkind = \"{}\"\nstrength = {}\nblur = {}\n",
            key(app),
            g.kind.as_str(),
            g.strength,
            g.blur
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_and_font_apps_are_targets_except_palette_itself() {
        for app in GLASS_APPS.iter().chain(&crate::settings::FONT_APPS) {
            let known = *app == "palette" || crate::targets::ALL.iter().any(|t| t.name == *app);
            assert!(known, "`{app}` is not a target (renamed?)");
        }
    }

    #[test]
    fn glass_kinds() {
        assert_eq!(TermGlass::parse("Off").unwrap(), TermGlass::Solid);
        assert_eq!(TermGlass::parse("liquid").unwrap(), TermGlass::LiquidGlass);
        assert!(TermGlass::parse("frosted").is_err());
        assert!(TermGlass::kinds("ghostty").contains(&TermGlass::LiquidClear));
        assert!(!TermGlass::kinds("kitty").contains(&TermGlass::LiquidClear));
        for kind in TermGlass::kinds("ghostty") {
            assert_eq!(TermGlass::parse(kind.as_str()).unwrap(), *kind);
        }
    }
}
