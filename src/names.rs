//! Themes by name, and apps pinned to one: display names (`palette rename`) and pins
//! (`palette pin`).

use anyhow::{Result, bail};

use crate::{Paths, Switch, lock, rerender, settings, state, targets, theme};

/// The theme a name means: a theme's folder name as it is, else a display name (`palette
/// rename`, any case), else the name unchanged (so the error says it doesn't exist).
pub fn resolve(paths: &Paths, name: &str) -> String {
    if paths.themes().join(name).is_dir() || theme::is_bundled(name) {
        return name.to_string();
    }
    let wanted = name.trim().to_lowercase();
    settings::load(paths)
        .unwrap_or_default()
        .names
        .into_iter()
        .find(|(_, shown)| shown.to_lowercase() == wanted)
        .map_or_else(|| name.to_string(), |(theme, _)| theme)
}

/// The name a theme is shown by: its display name if it has one, else its folder name.
pub fn title(paths: &Paths, theme: &str) -> String {
    settings::load(paths)
        .ok()
        .and_then(|s| s.names.get(theme).cloned())
        .unwrap_or_else(|| theme.to_string())
}

/// `palette rename <theme> <name>`: a name shown instead of the folder's
/// (picker, quick switcher, bar pill, toast, `palette list`); `palette set` takes either.
/// `None` (or the folder name itself) gives the folder name back. Returns the name shown now.
pub fn rename(paths: &Paths, theme: &str, shown: Option<&str>) -> Result<String> {
    let _lock = lock::exclusive(paths)?;
    let names: Vec<String> = theme::list(paths)?.into_iter().map(|(n, _)| n).collect();
    if !names.iter().any(|n| n == theme) {
        bail!(crate::problem::Problem::NoSuchTheme { name: theme.into() });
    }
    let shown = shown
        .map(str::trim)
        .filter(|n| !n.is_empty() && *n != theme);
    let changed = settings::update(paths, |s| {
        if let Some(n) = shown {
            if n.chars().count() > 40 {
                bail!("a name is at most 40 characters");
            }
            // The bar pill writes it inside shell quotes, so no quote, backslash, $ or backtick.
            if n.chars()
                .any(|c| c.is_control() || matches!(c, '"' | '\\' | '$' | '`'))
            {
                bail!("a name can't have \" \\ $ ` or line breaks");
            }
            let lower = n.to_lowercase();
            if names
                .iter()
                .any(|other| other != theme && other.to_lowercase() == lower)
            {
                bail!("`{n}` is another theme's name");
            }
            if let Some((other, _)) = s
                .names
                .iter()
                .find(|(other, v)| *other != theme && v.to_lowercase() == lower)
            {
                bail!("`{n}` is already {other}'s name");
            }
        }
        let before = s.names.get(theme).cloned();
        match shown {
            Some(n) => s.names.insert(theme.to_string(), n.to_string()),
            None => s.names.remove(theme),
        };
        Ok(s.names.get(theme) != before.as_ref())
    })?;
    if changed {
        drop(_lock);
        // The bar's theme pill shows the name: only its file, if this is the active theme.
        if state::current_theme(paths)?.as_deref() == Some(theme) {
            rerender(paths, Some(&["sketchybar-item"]))?;
        }
    }
    Ok(shown.unwrap_or(theme).to_string())
}

/// One pinned app: the app keeps `theme` whatever the main theme is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub app: String,
    pub theme: String,
    /// The theme folder is gone: the app follows the main theme until the pin is cleared.
    pub missing: bool,
}

/// Every pin, by app.
pub fn pins(paths: &Paths) -> Result<Vec<Pin>> {
    let names: Vec<String> = theme::list(paths)?.into_iter().map(|(n, _)| n).collect();
    Ok(settings::load(paths)?
        .pins
        .into_iter()
        .map(|(app, theme)| Pin {
            missing: !names.contains(&theme),
            app,
            theme,
        })
        .collect())
}

/// Pin `app` to `theme` (`palette pin ghostty tokyo-night`), or (`None`) let it follow the
/// main theme again. Any app with a file can be pinned, the bar and borders too; light/dark
/// and the wallpaper always follow the main theme. Re-renders only that app, in place (no
/// Undo step), like a glass setting. Returns the re-render, `None` when nothing changed or
/// no theme is active yet.
pub fn pin(paths: &Paths, app: &str, theme_name: Option<&str>) -> Result<Option<Switch>> {
    let Some(target) = targets::get(app) else {
        bail!("no app called {app}: see `palette apps`");
    };
    if target.output.is_none() {
        bail!("{app} has no colours of its own to pin");
    }
    let theme_name = theme_name.map(|t| resolve(paths, t));
    if let Some(t) = &theme_name
        && !theme::list(paths)?.iter().any(|(n, _)| n == t)
    {
        bail!(crate::problem::Problem::NoSuchTheme { name: t.clone() });
    }
    let changed = settings::update(paths, |s| {
        let before = s.pins.get(app).cloned();
        match &theme_name {
            Some(t) => s.pins.insert(app.to_string(), t.clone()),
            None => s.pins.remove(app),
        };
        Ok(s.pins.get(app) != before.as_ref())
    })?;
    if !changed {
        return Ok(None);
    }
    rerender(paths, Some(&[target.name]))
}

/// After a theme is removed: the apps pinned to it follow the main theme again (re-rendered
/// in place). Returns those apps, for the message.
pub fn unpin_theme(paths: &Paths, theme_name: &str) -> Result<Vec<String>> {
    let apps = settings::update(paths, |s| {
        let apps: Vec<String> = s
            .pins
            .iter()
            .filter(|(_, t)| *t == theme_name)
            .map(|(a, _)| a.clone())
            .collect();
        s.pins.retain(|_, t| t != theme_name);
        Ok(apps)
    })?;
    if apps.is_empty() {
        return Ok(apps);
    }
    let names: Vec<&str> = apps
        .iter()
        .filter_map(|a| targets::get(a).map(|t| t.name))
        .collect();
    rerender(paths, Some(&names))?;
    Ok(apps)
}
