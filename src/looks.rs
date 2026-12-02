//! The settings that change how things look: each one is saved and, when it changed, the
//! active theme is rendered again.

use anyhow::{Result, bail};

use crate::{
    Paths, changed_files, desktop, lock, monochrome, normalise, rerender, settings, state, targets,
    theme,
};

/// `palette check --level …` / `palette check <theme> --original on|off`: Palette's
/// readability fixes (`normalise`). `level` sets how hard they push for every theme;
/// `original` turns them off (true) or on (false) for one theme. `None` leaves each as it
/// is. When something changed and it touches the active theme, that theme is rendered
/// again so every app picks it up. Returns the level and the themes left original.
pub fn readability(
    paths: &Paths,
    level: Option<normalise::Level>,
    original: Option<(&str, bool)>,
) -> Result<(normalise::Level, std::collections::BTreeSet<String>)> {
    let _lock = lock::exclusive(paths)?;
    let active = state::current_theme(paths)?;
    let (rerender, level, original_colours) = settings::update(paths, |s| {
        let mut rerender = false;
        if let Some(l) = level
            && l != s.readability
        {
            s.readability = l;
            rerender = active.is_some();
        }
        if let Some((name, on)) = original {
            theme::load_original(paths, name)?; // a real theme, or a clear error
            let moved = if on {
                s.original_colours.insert(name.to_string())
            } else {
                s.original_colours.remove(name)
            };
            rerender |= moved && active.as_deref() == Some(name);
        }
        Ok((rerender, s.readability, s.original_colours.clone()))
    })?;
    if rerender {
        crate::rerender(paths, None)?;
    }
    Ok((level, original_colours))
}

/// `palette check --greys/--tint`, Settings → General (11f): what Palette does to monochrome
/// themes (`None` leaves a switch as it is). Saves, and renders the active theme again if
/// anything changed. Returns both switches as now set.
pub fn set_monochrome(
    paths: &Paths,
    greys: Option<bool>,
    tint: Option<bool>,
) -> Result<monochrome::Mono> {
    let _lock = lock::exclusive(paths)?;
    let (before, now) = settings::update(paths, |s| {
        let before = s.monochrome;
        if let Some(g) = greys {
            s.monochrome.greys = g;
        }
        if let Some(t) = tint {
            s.monochrome.tint = t;
        }
        Ok((before, s.monochrome))
    })?;
    if now != before && state::current_theme(paths)?.is_some() {
        rerender(paths, None)?;
    }
    Ok(now)
}

/// `palette obsidian`: the active-pane ring and dimming in Obsidian (`None`
/// leaves that one as it is). Saves the choice and, if anything changed and a
/// theme is active, renders it again so Obsidian picks it up live.
/// Returns (ring, dim) as now set.
pub fn obsidian_look(paths: &Paths, ring: Option<bool>, dim: Option<bool>) -> Result<(bool, bool)> {
    let _lock = lock::exclusive(paths)?;
    let (before, now) = settings::update(paths, |s| {
        let before = (s.obsidian_ring, s.obsidian_dim);
        s.obsidian_ring = ring.unwrap_or(s.obsidian_ring);
        s.obsidian_dim = dim.unwrap_or(s.obsidian_dim);
        Ok((before, (s.obsidian_ring, s.obsidian_dim)))
    })?;
    if now != before && state::current_theme(paths)?.is_some() {
        rerender(paths, Some(&["obsidian"]))?;
    }
    Ok(now)
}

/// `palette zed`: Zed's window glass (off, blurred, clear) and how
/// see-through it is (0-100); `None` leaves that one. Saves the choice and, if
/// it changed and a theme is active, renders it again. A new glass kind also
/// re-points Zed's `theme` setting, as Zed only re-applies a window's blur
/// when its settings change. Returns the settings as now set.
pub fn zed_look(
    paths: &Paths,
    glass: Option<settings::Glass>,
    strength: Option<u8>,
) -> Result<(settings::Glass, u8)> {
    let _lock = lock::exclusive(paths)?;
    let (before, now, zed_on) = settings::update(paths, |s| {
        let before = (s.zed_glass, s.zed_strength);
        s.zed_glass = glass.unwrap_or(s.zed_glass);
        s.zed_strength = strength.map_or(s.zed_strength, |n| n.min(100));
        Ok((before, (s.zed_glass, s.zed_strength), s.is_on("zed")))
    })?;
    if now != before {
        if state::current_theme(paths)?.is_some() {
            rerender(paths, Some(&["zed"]))?;
        }
        if now.0 != before.0 && zed_on {
            targets::zed::select(paths)?;
        }
    }
    Ok(now)
}

/// `palette glass <app>`: a terminal's window glass (kind, strength, blur;
/// `None` leaves that one). Saves the choice and, if it changed and a theme
/// is active, renders it again so the app reloads. Returns the glass as now set.
pub fn glass(
    paths: &Paths,
    app: &str,
    kind: Option<settings::TermGlass>,
    strength: Option<u8>,
    blur: Option<u8>,
) -> Result<settings::WindowGlass> {
    if !settings::GLASS_APPS.contains(&app) {
        bail!(
            "window glass is for {} (Zed has its own: `palette zed`)",
            settings::GLASS_APPS.join(", ")
        );
    }
    if let Some(k) = kind
        && !settings::TermGlass::kinds(app).contains(&k)
    {
        let offered: Vec<&str> = settings::TermGlass::kinds(app)
            .iter()
            .map(|k| k.as_str())
            .collect();
        bail!(
            "{app} has no {} glass (it offers {})",
            k.as_str(),
            offered.join(", ")
        );
    }
    let _lock = lock::exclusive(paths)?;
    let (before, now) = settings::update(paths, |s| {
        let before = s.glass_saved(app);
        let now = settings::WindowGlass {
            kind: kind.unwrap_or(before.kind),
            strength: strength.map_or(before.strength, |n| n.min(100)),
            blur: blur.map_or(before.blur, |n| n.min(100)),
        };
        if now != before {
            s.glass.insert(app.to_string(), now);
        }
        Ok((before, now))
    })?;
    if now != before && state::current_theme(paths)?.is_some() {
        rerender(paths, Some(&[app]))?;
    }
    Ok(now)
}

/// `palette font <app>`: an app's font size and family. `None` leaves that part,
/// `Some(None)` gives it back to your own setting. Terminals: saved, then the active theme is
/// rendered again so Palette's file for that app carries the lines. Editors (Zed, VSCodium):
/// one key in their settings.json, your value kept to put back. Returns the font as now set.
pub fn font(
    paths: &Paths,
    app: &str,
    size: Option<Option<f32>>,
    family: Option<Option<String>>,
) -> Result<settings::AppFont> {
    if !settings::FONT_APPS.contains(&app) {
        bail!("fonts are for {}", settings::FONT_APPS.join(", "));
    }
    let size = size
        .map(|s| s.map(settings::font_size).transpose())
        .transpose()?;
    let family = family.map(|f| f.map(|f| f.trim().to_string()));
    if let Some(Some(f)) = &family {
        crate::font::check_family(f)?;
    }
    let _lock = lock::exclusive(paths)?;
    let (before, now) = settings::update(paths, |s| {
        let before = s.fonts.get(app).cloned().unwrap_or_default();
        let now = settings::AppFont {
            size: size.unwrap_or(before.size),
            family: family.unwrap_or_else(|| before.family.clone()),
        };
        if now != before {
            if now.is_empty() {
                s.fonts.remove(app);
            } else {
                s.fonts.insert(app.to_string(), now.clone());
            }
        }
        Ok((before, now))
    })?;
    if now != before {
        if crate::font::is_editor(app) {
            // Both editors watch their settings.json, so the change shows by itself.
            crate::font::apply_editor(paths, app, &now)?;
        } else if state::current_theme(paths)?.is_some() {
            rerender(paths, Some(&[app]))?;
        }
    }
    Ok(now)
}

/// `palette ui --windows … --click …`: how the app keeps its windows and what a click on its
/// menu bar icon opens. `None` leaves a choice as it is; returns both as they are now. The
/// running app reads them when it next opens a window, so no restart is needed.
pub fn app_prefs(
    paths: &Paths,
    windows: Option<settings::AppWindows>,
    click: Option<settings::MenuClick>,
) -> Result<(settings::AppWindows, settings::MenuClick)> {
    let _lock = lock::exclusive(paths)?;
    settings::update(paths, |s| {
        s.windows = windows.unwrap_or(s.windows);
        s.menu_click = click.unwrap_or(s.menu_click);
        Ok((s.windows, s.menu_click))
    })
}

/// `palette ui --close-idle-settings on|off`: with windows on demand, close Settings after
/// ten minutes without focus even while it's open. `None` leaves it; returns whether it's on.
pub fn set_close_idle_settings(paths: &Paths, on: Option<bool>) -> Result<bool> {
    settings::update(paths, |s| {
        s.close_idle_settings = on.unwrap_or(s.close_idle_settings);
        Ok(s.close_idle_settings)
    })
}

/// `palette ui --reopen picker|settings|quick-switcher`: what opening Palette again shows
/// while it runs. `None` leaves it; returns it as it is now.
pub fn set_reopen(paths: &Paths, reopen: Option<settings::Reopen>) -> Result<settings::Reopen> {
    settings::update(paths, |s| {
        s.reopen = reopen.unwrap_or(s.reopen);
        Ok(s.reopen)
    })
}

/// `palette hotkey <combo>`: the overlay hotkey, in its normal form (`alt+shift+t`). Returns it.
pub fn set_hotkey(paths: &Paths, combo: &str) -> Result<String> {
    let combo = settings::normalise_hotkey(combo)?;
    settings::update(paths, |s| {
        s.hotkey = combo.clone();
        Ok(())
    })?;
    Ok(combo)
}

/// The welcome tour was finished or skipped (`false`: show it again next launch).
pub fn set_welcomed(paths: &Paths, done: bool) -> Result<()> {
    settings::update(paths, |s| {
        s.welcomed = done;
        Ok(())
    })
}

/// `palette log [on|off]`: one line per switch in `palette.log`. `None` leaves it; returns
/// whether it's on now.
pub fn set_log(paths: &Paths, on: Option<bool>) -> Result<bool> {
    settings::update(paths, |s| {
        s.log = on.unwrap_or(s.log);
        Ok(s.log)
    })
}

/// `palette performance [on|off] [--glass on|off] …`: Performance mode. `on` switches it
/// (`None` leaves it), `parts` chooses what it covers. When anything changed, the theme is
/// rendered again (window glass), Zed's window kind is re-pointed, and a bar or borders that
/// Palette manages are written again, without a backup (the saved settings never change).
pub fn performance(
    paths: &Paths,
    on: Option<bool>,
    parts: &[(&str, bool)],
) -> Result<settings::Performance> {
    let _lock = lock::exclusive(paths)?;
    let (before, now, bar_on, zed_glass) = settings::update(paths, |s| {
        let before = s.performance;
        if let Some(on) = on {
            s.performance.on = on;
        }
        for (part, value) in parts {
            s.performance.set_part(part, *value)?;
        }
        let zed_glass = s.is_on("zed") && s.zed_glass != settings::Glass::Off;
        Ok((before, s.performance, s.is_on("sketchybar"), zed_glass))
    })?;
    if now == before {
        return Ok(now);
    }
    // Only what the mode writes differently, before and after, needs writing again. The
    // bar first, without a reload; then the theme (glass), which reloads SketchyBar only if
    // its colours file changed. The bar is reloaded once either way: two reloads at once
    // scramble it.
    let glass = before.glass_now() != now.glass_now();
    let bar = before.bar_now() != now.bar_now() || before.stats_now() != now.stats_now();
    let bar_written = bar && desktop::rewrite(paths, desktop::Tool::Bar, false)?.is_some();
    let theme_reloaded_bar = match glass.then(|| rerender(paths, None)).transpose()?.flatten() {
        Some(r) => bar_on && changed_files(&r.changes).contains(&"sketchybar.sh"),
        None => false,
    };
    if bar_written && !theme_reloaded_bar {
        desktop::reload(paths, desktop::Tool::Bar);
    }
    if glass && zed_glass {
        targets::zed::select(paths)?;
    }
    if before.borders_now() != now.borders_now() {
        desktop::rewrite(paths, desktop::Tool::Borders, true)?;
    }
    Ok(now)
}

/// Herdr's frost, one switch that lasts (`targets/herdr_app/frost.rs`):
/// on, Herdr shows Palette's frosted copy of your layout (`window_blur`) from now on, across
/// restarts; the glass is set to Clear if it isn't, as the blur only shows through see-through
/// colours. Off, Herdr goes back to your layout and the copy to the Bin. Needs Herdr open.
pub fn herdr_frost(paths: &Paths, on: bool) -> Result<String> {
    if on && settings::load(paths)?.glass_saved("herdr-app").kind != settings::TermGlass::Clear {
        glass(
            paths,
            "herdr-app",
            Some(settings::TermGlass::Clear),
            None,
            None,
        )?;
    }
    let _lock = lock::exclusive(paths)?;
    settings::update(paths, |s| {
        if on {
            let from = targets::herdr_app::frost_on(paths, s.herdr_frost.as_deref())?;
            s.herdr_frost = Some(from.clone());
            Ok(format!(
                "Herdr uses a frosted copy of your `{from}` layout from now on (layouts/palette-glass.json)"
            ))
        } else {
            let from = s.herdr_frost.clone().unwrap_or_else(|| "main".into());
            targets::herdr_app::frost_off(paths, &from)?;
            s.herdr_frost = None;
            Ok(format!("Herdr is back on your `{from}` layout"))
        }
    })
}

/// Is Herdr showing Palette's frosted copy now?
pub fn herdr_frost_on(paths: &Paths) -> bool {
    targets::herdr_app::frost_is_on(paths)
}
