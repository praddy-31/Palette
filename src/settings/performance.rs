use anyhow::{Result, bail};
use toml::Table;

use super::{flag, section};

/// Performance mode: one switch, and which parts it covers. It changes only what Palette
/// writes, never your saved choices, so turning it off puts every look back as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Performance {
    pub on: bool,
    /// Every app with Palette glass solid: the terminals, Dispatch, EasyPlots, the Habit
    /// Tracker and Zed.
    pub glass: bool,
    /// SketchyBar without blur, its pills and background opaque (when Palette manages it).
    pub bar: bool,
    /// JankyBorders plain: no glow, normal resolution (hidpi off), when Palette manages it.
    pub borders: bool,
    /// The bar slower: stats [`PERFORMANCE_STATS_TIMES`] as rarely, every other timed pill
    /// [`PERFORMANCE_PILL_TIMES`] (Time left: 600 s), never the clock (saved key `stats`).
    pub stats: bool,
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            on: false,
            glass: true,
            bar: true,
            borders: true,
            stats: true,
        }
    }
}

/// Performance mode's bar: fixed multiples, not a setting. Stats update
/// 10× as rarely (3 s → 30 s), every other timed pill 3× (at most [`PERFORMANCE_MAX_EVERY`]; Time left on its default gets 600 s, see `bar::render`);
/// the clock never slows, as its minute would be wrong.
pub const PERFORMANCE_STATS_TIMES: u32 = 10;
pub const PERFORMANCE_PILL_TIMES: u32 = 3;
pub const PERFORMANCE_MAX_EVERY: u32 = 3600;

impl Performance {
    pub fn glass_now(&self) -> bool {
        self.on && self.glass
    }
    pub fn bar_now(&self) -> bool {
        self.on && self.bar
    }
    pub fn borders_now(&self) -> bool {
        self.on && self.borders
    }
    pub fn stats_now(&self) -> bool {
        self.on && self.stats
    }

    /// The parts by name, for the CLI and the app (`glass`, `bar`, `borders`, `stats`).
    pub const PARTS: [&'static str; 4] = ["glass", "bar", "borders", "stats"];

    pub fn part(&self, name: &str) -> Option<bool> {
        match name {
            "glass" => Some(self.glass),
            "bar" => Some(self.bar),
            "borders" => Some(self.borders),
            "stats" => Some(self.stats),
            _ => None,
        }
    }

    pub fn set_part(&mut self, name: &str, on: bool) -> Result<()> {
        match name {
            "glass" => self.glass = on,
            "bar" => self.bar = on,
            "borders" => self.borders = on,
            "stats" => self.stats = on,
            other => bail!(
                "Performance mode covers {} (not `{other}`)",
                Self::PARTS.join(", ")
            ),
        }
        Ok(())
    }
}

pub(super) fn read(t: &Table) -> Performance {
    let saved = section(t, "performance");
    let base = Performance::default();
    Performance {
        on: flag(saved, "on", base.on),
        glass: flag(saved, "glass", base.glass),
        bar: flag(saved, "bar", base.bar),
        borders: flag(saved, "borders", base.borders),
        stats: flag(saved, "stats", base.stats),
    }
}

pub(super) fn write(p: Performance) -> String {
    if p == Performance::default() {
        return String::new();
    }
    format!(
        "\n# Performance mode (`palette performance`): on, and which parts it covers\n\
         [performance]\non = {}\nglass = {}\nbar = {}\nborders = {}\nstats = {}\n",
        p.on, p.glass, p.bar, p.borders, p.stats
    )
}
