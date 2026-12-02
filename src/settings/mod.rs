//! `~/.config/palette/settings.toml`: preferences. The overlay hotkey and
//! which apps Palette themes (`[apps]`, all on unless
//! set to `false`). Plain TOML so it can be edited by hand; `palette hotkey`
//! and `palette apps` edit it from the command line.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;

use anyhow::{Context, Result};
use toml::{Table, Value};

use crate::paths::Paths;

mod app;
mod apps;
mod fonts;
mod glass;
mod hotkey;
mod performance;
mod themes;

pub use app::{AppWindows, MenuClick, Reopen};
pub use fonts::{AppFont, FONT_APPS, FONT_SIZES, font_size};
pub use glass::{GLASS_APPS, Glass, TermGlass, WindowGlass};
pub use hotkey::{DEFAULT_HOTKEY, normalise_hotkey};
pub use performance::{
    PERFORMANCE_MAX_EVERY, PERFORMANCE_PILL_TIMES, PERFORMANCE_STATS_TIMES, Performance,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Normalised: lowercase modifiers in a fixed order, then the key (`alt+shift+t`).
    pub hotkey: String,
    /// Apps the user keeps on their own look (target names, `wallpaper`, `appearance`).
    pub off: BTreeSet<String>,
    /// The app's welcome tour has been seen (it opens on first launch until then).
    pub welcomed: bool,
    /// Theme name → the wallpaper (file name) it starts with (`palette bg default`).
    pub wallpapers: BTreeMap<String, String>,
    /// Obsidian: an accent ring around the active pane when the editor is split.
    pub obsidian_ring: bool,
    /// Obsidian: fade the other panes a little.
    pub obsidian_dim: bool,
    /// Zed: solid, or a see-through window, blurred or clear (`palette zed`).
    pub zed_glass: Glass,
    /// Zed: how see-through the glass is, 0 (solid) to 100 (fully clear).
    pub zed_strength: u8,
    /// Terminal windows (`palette glass`): app name → its glass. Apps not
    /// listed keep their own setting ([`WindowGlass::default`]).
    pub glass: BTreeMap<String, WindowGlass>,
    /// Font size and family per app (`palette font`): app → its font. Apps not
    /// listed, and empty parts, keep your own.
    pub fonts: BTreeMap<String, AppFont>,
    /// Day and night themes on a schedule (`palette schedule`).
    pub schedule: crate::schedule::Schedule,
    /// Favourite themes, in the order added (at most ten; `palette fav`).
    pub favourites: Vec<String>,
    /// What plain `palette next`/`prev` and the bar pill step through.
    pub next_cycles: crate::favourites::Cycle,
    /// Performance mode (`palette performance`): solid windows and a plainer desktop.
    pub performance: Performance,
    /// The app's windows: all kept loaded, or made when opened (`palette ui --windows`).
    pub windows: AppWindows,
    /// What a click on the menu bar icon (and the bar's theme pill) opens (`palette ui --click`).
    pub menu_click: MenuClick,
    /// What opening Palette again shows (Finder, Spotlight, `open -a Palette`) while it runs.
    pub reopen: Reopen,
    /// One line per switch in `palette.log` (`palette log`); off by default.
    pub log: bool,
    /// Windows on demand: also close Settings after 10 minutes without focus, even
    /// while it's open (on another workspace, behind other windows). Off by default.
    pub close_idle_settings: bool,
    /// Readability fixes applied when a theme is used (`palette check --level`).
    pub readability: crate::normalise::Level,
    /// Glass lift set by hand, per theme (Settings → My themes): 0 = off, 1-100 = that
    /// much stronger than Auto (`glass::Lift`). A theme not listed lifts on Auto.
    pub glass_lift: BTreeMap<String, u8>,
    /// Display names (`palette rename`): theme folder → the name shown. The
    /// folder keeps its name, so updates, favourites, recents and edits keep working.
    pub names: BTreeMap<String, String>,
    /// Pinned apps (`palette pin`): target name → the theme it keeps whatever
    /// the main theme is. Light/dark and the wallpaper always follow the main theme.
    pub pins: BTreeMap<String, String>,
    /// Herdr's frost: the layout you used before Palette switched Herdr to
    /// its frosted copy (`palette-glass`); `None` when Frost is off.
    pub herdr_frost: Option<String>,
    /// Scrolling on the bar's theme pill switches theme (on by default; `palette fav scroll`).
    pub bar_scroll: bool,
    /// Monochrome themes: spaced greys (on by default) and a theme-hue tint (off).
    pub monochrome: crate::monochrome::Mono,
    /// Themes shown exactly as their authors made them (`palette check <theme> --original on`).
    pub original_colours: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.into(),
            off: BTreeSet::new(),
            welcomed: false,
            wallpapers: BTreeMap::new(),
            obsidian_ring: true,
            obsidian_dim: true,
            zed_glass: Glass::Blurred,
            zed_strength: 50,
            glass: BTreeMap::new(),
            fonts: BTreeMap::new(),
            schedule: Default::default(),
            favourites: Vec::new(),
            next_cycles: crate::favourites::Cycle::All,
            performance: Performance::default(),
            windows: AppWindows::Ready,
            menu_click: MenuClick::Picker,
            reopen: Reopen::Picker,
            log: false,
            close_idle_settings: false,
            readability: crate::normalise::Level::Minimal,
            monochrome: crate::monochrome::Mono::default(),
            bar_scroll: true,
            glass_lift: BTreeMap::new(),
            names: BTreeMap::new(),
            pins: BTreeMap::new(),
            herdr_frost: None,
            original_colours: BTreeSet::new(),
        }
    }
}

impl Settings {
    /// Does Palette theme this app? One list for the whole machine, every
    /// desktop session alike.
    pub fn is_on(&self, app: &str) -> bool {
        !self.off.contains(app)
    }

    /// A window's glass as Palette writes it now: solid in Performance mode, else
    /// [`Settings::glass_saved`].
    pub fn glass(&self, app: &str) -> WindowGlass {
        let saved = self.glass_saved(app);
        if self.performance.glass_now() {
            WindowGlass {
                kind: TermGlass::Solid,
                ..saved
            }
        } else {
            saved
        }
    }

    /// A terminal's window glass as chosen (its own setting unless chosen in Palette).
    pub fn glass_saved(&self, app: &str) -> WindowGlass {
        let g = self.glass.get(app).copied().unwrap_or_default();
        if app == "palette" && g.kind == TermGlass::Own {
            // Solid until you choose: the look Palette's windows always had.
            WindowGlass {
                kind: TermGlass::Solid,
                ..g
            }
        } else {
            g
        }
    }

    /// Zed's window as Palette writes it now (solid in Performance mode).
    pub fn zed_glass_now(&self) -> Glass {
        if self.performance.glass_now() {
            Glass::Off
        } else {
            self.zed_glass
        }
    }
}

fn file(paths: &Paths) -> std::path::PathBuf {
    paths.root().join("settings.toml")
}

pub fn load(paths: &Paths) -> Result<Settings> {
    let path = file(paths);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let mut table: Table = text
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    migrate(&mut table);
    let t = &table;
    let (hotkey, welcomed) = hotkey::read(t)?;
    let (zed_glass, zed_strength) = glass::read_zed(t)?;
    let glass = glass::read(t)?;
    let (favourites, next_cycles, bar_scroll) = themes::read_switching(t)?;
    let (windows, menu_click, reopen, close_idle_settings, log) = app::read(t)?;
    let (readability, original_colours, monochrome) = themes::read_colours(t)?;
    let (obsidian_ring, obsidian_dim) = apps::read_obsidian(t);
    Ok(Settings {
        hotkey,
        off: apps::read_off(t),
        welcomed,
        wallpapers: read_texts(t, "wallpapers"),
        obsidian_ring,
        obsidian_dim,
        zed_glass,
        zed_strength,
        glass,
        fonts: fonts::read(t),
        schedule: crate::schedule::from_toml(t.get("schedule")),
        favourites,
        next_cycles,
        performance: performance::read(t),
        windows,
        menu_click,
        reopen,
        log,
        close_idle_settings,
        readability,
        glass_lift: themes::read_glass_lift(t),
        names: read_texts(t, "names"),
        pins: read_texts(t, "pins"),
        herdr_frost: apps::read_herdr(t),
        bar_scroll,
        monochrome,
        original_colours,
    })
}

/// Forms older versions wrote, turned into today's before anything reads them.
fn migrate(table: &mut Table) {
    // Zed's glass was an on/off.
    if let Some(glass) = table.get_mut("zed").and_then(|z| z.get_mut("glass"))
        && let Some(on) = glass.as_bool()
    {
        *glass = if on { Glass::Blurred } else { Glass::Off }.as_str().into();
    }
    // "Glass +" was an on/off per "theme/wallpaper"; it judged against the brightest tenth,
    // about the middle of today's slider.
    if let Some(Value::Array(pairs)) = table.remove("strong_lift") {
        let mut lift = match table.remove("glass_lift") {
            Some(Value::Table(lift)) => lift,
            _ => Table::new(),
        };
        for pair in pairs.iter().filter_map(Value::as_str) {
            if let Some((theme, _)) = pair.rsplit_once('/')
                && !lift.get(theme).is_some_and(Value::is_integer)
            {
                lift.insert(theme.into(), 50.into());
            }
        }
        table.insert("glass_lift".into(), lift.into());
    }
}

/// Change the settings: take the lock, load, run `change`, write the file back if it changed.
/// The only way to write `settings.toml`, so two changes at once never undo each other. The
/// lock is re-entrant, so a caller already holding it (it renders afterwards) may call this.
pub fn update<T>(paths: &Paths, change: impl FnOnce(&mut Settings) -> Result<T>) -> Result<T> {
    let _lock = crate::lock::exclusive(paths)?;
    let mut settings = load(paths)?;
    let before = settings.clone();
    let out = change(&mut settings)?;
    if settings != before {
        save(paths, &settings)?;
    }
    Ok(out)
}

fn save(paths: &Paths, settings: &Settings) -> Result<()> {
    // No `..`: a new setting does not compile until it is written.
    let Settings {
        hotkey,
        off,
        welcomed,
        wallpapers,
        obsidian_ring,
        obsidian_dim,
        zed_glass,
        zed_strength,
        glass,
        fonts,
        schedule,
        favourites,
        next_cycles,
        performance,
        windows,
        menu_click,
        reopen,
        log,
        close_idle_settings,
        readability,
        glass_lift,
        names,
        pins,
        herdr_frost,
        bar_scroll,
        monochrome,
        original_colours,
    } = settings;
    let text = [
        hotkey::write(hotkey, *welcomed),
        themes::write_switching(favourites, *next_cycles, *bar_scroll),
        app::write(*windows, *menu_click, *reopen, *close_idle_settings, *log),
        themes::write_colours(*readability, original_colours, *monochrome),
        apps::write_off(off),
        write_map(
            "# The wallpaper each theme starts with (`palette bg default`)\n[wallpapers]",
            wallpapers,
            |file| quoted(file),
        ),
        write_map(
            "# Glass lift by hand, per theme (Settings → My themes): 0 = off, 1-100 = stronger than Auto\n[glass_lift]",
            glass_lift,
            u8::to_string,
        ),
        write_map(
            "# Names shown instead of the theme's folder name (`palette rename`)\n[names]",
            names,
            |shown| quoted(shown),
        ),
        apps::write_herdr(herdr_frost.as_deref()),
        write_map(
            "# Apps that keep their own theme (`palette pin`)\n[pins]",
            pins,
            |theme| quoted(theme),
        ),
        apps::write_obsidian(*obsidian_ring, *obsidian_dim),
        glass::write_zed(*zed_glass, *zed_strength),
        glass::write(glass),
        fonts::write(fonts),
        performance::write(*performance),
        crate::schedule::to_toml(schedule),
    ]
    .concat();
    crate::atomic::write(&file(paths), text)
}

fn flag(table: Option<&Table>, key: &str, or: bool) -> bool {
    table
        .and_then(|t| t.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(or)
}

/// A word with a fixed set of values; a missing one is the default, an unknown one an error.
fn word<T: Default>(table: &Table, key: &str, parse: fn(&str) -> Result<T>) -> Result<T> {
    match table.get(key).and_then(Value::as_str) {
        Some(word) => parse(word).with_context(|| format!("settings.toml: {key}")),
        None => Ok(T::default()),
    }
}

fn section<'a>(table: &'a Table, key: &str) -> Option<&'a Table> {
    table.get(key).and_then(Value::as_table)
}

/// The text values in an array.
fn list<'a>(table: &'a Table, key: &str) -> impl Iterator<Item = String> + 'a {
    let items = table.get(key).and_then(Value::as_array);
    items
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
}

fn read_texts(table: &Table, key: &str) -> BTreeMap<String, String> {
    read_map(table, key, |v| v.as_str().map(String::from))
}

fn read_map<V>(
    table: &Table,
    key: &str,
    value: impl Fn(&Value) -> Option<V>,
) -> BTreeMap<String, V> {
    section(table, key)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), value(v)?)))
        .collect()
}

/// A section with one line per entry; nothing at all when it is empty.
fn write_map<V>(heading: &str, map: &BTreeMap<String, V>, value: impl Fn(&V) -> String) -> String {
    if map.is_empty() {
        return String::new();
    }
    let lines: String = map
        .iter()
        .map(|(k, v)| format!("{} = {}\n", key(k), value(v)))
        .collect();
    format!("\n{heading}\n{lines}")
}

/// A TOML key: bare when it can be, else quoted.
fn key(k: &str) -> String {
    let bare = k
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if bare { k.into() } else { quoted(k) }
}

fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

fn array<'a>(items: impl IntoIterator<Item = &'a String>) -> Value {
    Value::Array(items.into_iter().map(|i| i.as_str().into()).collect())
}

#[cfg(test)]
mod tests {
    use anyhow::bail;

    use super::*;

    #[test]
    fn updates_from_many_threads_lose_nothing() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(d.path());
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let paths = paths.clone();
                std::thread::spawn(move || {
                    for i in 0..10 {
                        update(&paths, |s| {
                            s.names.insert(format!("t{t}-{i}"), "x".into());
                            Ok(())
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(load(&paths).unwrap().names.len(), 80);
    }

    #[test]
    fn a_caller_holding_the_lock_can_update_and_a_refused_change_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(d.path());
        let _held = crate::lock::exclusive(&paths).unwrap();
        update(&paths, |s| {
            s.welcomed = true;
            Ok(())
        })
        .unwrap();
        assert!(load(&paths).unwrap().welcomed);
        let before = fs::read(file(&paths)).unwrap();
        update(&paths, |s| -> Result<()> {
            s.welcomed = false;
            bail!("no")
        })
        .unwrap_err();
        assert_eq!(fs::read(file(&paths)).unwrap(), before);
    }

    #[test]
    fn load_and_save() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(home.path());
        assert_eq!(load(&paths).unwrap(), Settings::default());
        let mut s = Settings {
            hotkey: "ctrl+cmd+p".into(),
            ..Settings::default()
        };
        s.off.insert("sketchybar".into());
        s.obsidian_dim = false;
        s.favourites = vec!["nord".into(), "tokyo-night".into()];
        s.next_cycles = crate::favourites::Cycle::Favourites;
        s.windows = AppWindows::AllOnDemand;
        s.menu_click = MenuClick::Quick;
        s.log = true;
        s.close_idle_settings = true;
        s.readability = crate::normalise::Level::Strong;
        s.original_colours.insert("ash".into());
        s.pins.insert("ghostty".into(), "nord".into());
        s.herdr_frost = Some("main".into());
        s.glass.insert(
            "ghostty".into(),
            WindowGlass {
                kind: TermGlass::LiquidClear,
                strength: 35,
                blur: 60,
            },
        );
        s.glass.insert(
            "kitty".into(),
            WindowGlass {
                kind: TermGlass::Solid,
                ..Default::default()
            },
        );
        save(&paths, &s).unwrap();
        let back = load(&paths).unwrap();
        assert_eq!(back, s);
        assert!(!back.is_on("sketchybar") && back.is_on("ghostty"));
        assert_eq!(back.glass("wezterm"), WindowGlass::default());
    }

    /// Palette is menu-bar-only: an old `dock = true` still loads, and the next save drops it.
    #[test]
    fn old_dock_setting_is_ignored() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::fake_home(home.path());
        fs::create_dir_all(paths.root()).unwrap();
        fs::write(file(&paths), "hotkey = \"alt+shift+w\"\ndock = true\n").unwrap();
        let s = load(&paths).unwrap();
        assert_eq!(s.hotkey, "alt+shift+w");
        save(&paths, &s).unwrap();
        assert!(!fs::read_to_string(file(&paths)).unwrap().contains("dock"));
    }
}
