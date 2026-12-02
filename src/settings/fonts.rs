use std::collections::BTreeMap;

use anyhow::Result;
use toml::{Table, Value};

use super::{key, quoted, section};

/// Apps whose font Palette can set (`palette font`): the terminals through Palette's own
/// file, the editors through one key in their settings.json.
pub const FONT_APPS: [&str; 6] = [
    "ghostty",
    "kitty",
    "alacritty",
    "wezterm",
    "zed",
    "vscodium",
];

/// The smallest and largest font size Palette writes, in points.
pub const FONT_SIZES: (f32, f32) = (6.0, 48.0);

/// One app's font from Palette. `None` = yours (Palette writes no line for it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppFont {
    /// Points; halves allowed (Ghostty, kitty and Zed take 13.5).
    pub size: Option<f32>,
    pub family: Option<String>,
}

impl AppFont {
    pub fn is_empty(&self) -> bool {
        self.size.is_none() && self.family.is_none()
    }
}

/// A size as typed (`14`, `13.5`), rounded to a half point and kept in [`FONT_SIZES`].
pub fn font_size(n: f32) -> Result<f32> {
    let (lo, hi) = FONT_SIZES;
    if !n.is_finite() || n < lo || n > hi {
        anyhow::bail!("a font size goes from {lo} to {hi} points");
    }
    Ok((n * 2.0).round() / 2.0)
}

pub(super) fn read(t: &Table) -> BTreeMap<String, AppFont> {
    let mut out = BTreeMap::new();
    let fonts = section(t, "fonts");
    for app in FONT_APPS {
        let Some(t) = fonts.and_then(|f| section(f, app)) else {
            continue;
        };
        let size = t
            .get("size")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
            .and_then(|n| font_size(n as f32).ok());
        let family = t
            .get("family")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let font = AppFont { size, family };
        if !font.is_empty() {
            out.insert(app.to_string(), font);
        }
    }
    out
}

pub(super) fn write(fonts: &BTreeMap<String, AppFont>) -> String {
    let mut text = String::new();
    for (app, font) in fonts.iter().filter(|(_, f)| !f.is_empty()) {
        if text.is_empty() {
            text.push_str("\n# Fonts (`palette font <app>`): size in points and family; a missing one is your own\n");
        }
        text.push_str(&format!("[fonts.{}]\n", key(app)));
        if let Some(size) = font.size {
            text.push_str(&format!("size = {size}\n"));
        }
        if let Some(family) = &font.family {
            text.push_str(&format!("family = {}\n", quoted(family)));
        }
    }
    text
}
