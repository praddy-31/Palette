use anyhow::{Result, bail};
use toml::Table;

use super::{flag, word};

/// The app's windows: kept loaded so they open at once, or made when opened and
/// closed after a minute hidden, which frees their memory (each window is its own
/// WebKit process). `OnDemand` keeps the quick switcher loaded; `AllOnDemand` makes
/// it on demand too (the lightest, but the hotkey takes a second after a quiet minute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppWindows {
    #[default]
    Ready,
    OnDemand,
    AllOnDemand,
}

impl AppWindows {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::OnDemand => "on-demand",
            Self::AllOnDemand => "all-on-demand",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ready" | "keep" | "loaded" => Ok(Self::Ready),
            "on-demand" | "ondemand" | "demand" | "lazy" => Ok(Self::OnDemand),
            "all-on-demand" | "all" | "lightest" => Ok(Self::AllOnDemand),
            other => bail!("windows is ready, on-demand or all-on-demand (not `{other}`)"),
        }
    }
}

/// What opening Palette again shows while it runs (like EasyPlots, where
/// the first open starts it and the next ones open what you choose).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reopen {
    #[default]
    Picker,
    Settings,
    Quick,
}

impl Reopen {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Picker => "picker",
            Self::Settings => "settings",
            Self::Quick => "quick-switcher",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "picker" | "grid" => Ok(Self::Picker),
            "settings" | "prefs" => Ok(Self::Settings),
            "quick-switcher" | "quick" | "overlay" | "switcher" => Ok(Self::Quick),
            other => bail!("reopen is picker, settings or quick-switcher (not `{other}`)"),
        }
    }
}

/// What a click on Palette's menu bar icon opens. A window no choice uses is never
/// made when windows load on demand. The other two stay in the right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuClick {
    /// The native macOS menu (no window at all).
    Menu,
    /// The theme grid under the icon.
    #[default]
    Picker,
    /// The quick switcher in the middle of the screen.
    Quick,
}

impl MenuClick {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Picker => "picker",
            Self::Quick => "quick-switcher",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "menu" | "native" | "native-menu" => Ok(Self::Menu),
            "picker" | "grid" => Ok(Self::Picker),
            "quick-switcher" | "quick" | "overlay" | "switcher" => Ok(Self::Quick),
            other => bail!("click is menu, picker or quick-switcher (not `{other}`)"),
        }
    }
}

pub(super) fn read(t: &Table) -> Result<(AppWindows, MenuClick, Reopen, bool, bool)> {
    Ok((
        word(t, "windows", AppWindows::parse)?,
        word(t, "menu_click", MenuClick::parse)?,
        word(t, "reopen", Reopen::parse)?,
        flag(Some(t), "close_idle_settings", false),
        flag(Some(t), "log", false),
    ))
}

pub(super) fn write(
    windows: AppWindows,
    click: MenuClick,
    reopen: Reopen,
    close_idle: bool,
    log: bool,
) -> String {
    format!(
        "# The app (`palette ui`): windows \"ready\", \"on-demand\" or \"all-on-demand\"; menu bar click opens \"menu\", \"picker\" or \"quick-switcher\"\n\
         windows = \"{}\"\n\
         menu_click = \"{}\"\n\
         # Opening Palette again (Finder, Spotlight) while it runs: \"picker\", \"settings\" or \"quick-switcher\"\n\
         reopen = \"{}\"\n\
         # Windows on demand: close Settings after 10 minutes without focus, even while open\n\
         close_idle_settings = {close_idle}\n\
         # One line per switch in palette.log, on this Mac only (`palette log`)\n\
         log = {log}\n",
        windows.as_str(),
        click.as_str(),
        reopen.as_str(),
    )
}
