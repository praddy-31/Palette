//! `settings.toml`: every setting survives a save and a load, its text stays as it is, and old
//! or broken files read as they always have.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use palette::favourites::Cycle;
use palette::monochrome::Mono;
use palette::normalise::Level;
use palette::paths::Paths;
use palette::schedule::{Mode, Schedule};
use palette::settings::{
    self, AppFont, AppWindows, Glass, MenuClick, Performance, Reopen, Settings, TermGlass,
    WindowGlass,
};

const FULL: &str = include_str!("fixtures/settings-full.toml");
const DEFAULT: &str = include_str!("fixtures/settings-default.toml");

fn map<V>(pairs: impl IntoIterator<Item = (&'static str, V)>) -> BTreeMap<String, V> {
    pairs.into_iter().map(|(k, v)| (k.into(), v)).collect()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Every field away from its default. No `..`: a new field has to be added here.
fn full() -> Settings {
    Settings {
        hotkey: "ctrl+cmd+p".into(),
        off: set(&["bat", "sketchybar", "wallpaper"]),
        welcomed: true,
        wallpapers: map([
            ("nord", "a \"b\".png".to_string()),
            ("odd name", "c.png".into()),
        ]),
        obsidian_ring: false,
        obsidian_dim: false,
        zed_glass: Glass::Clear,
        zed_strength: 35,
        glass: map([
            (
                "ghostty",
                WindowGlass {
                    kind: TermGlass::LiquidClear,
                    strength: 35,
                    blur: 60,
                },
            ),
            (
                "herdr-app",
                WindowGlass {
                    kind: TermGlass::Clear,
                    strength: 0,
                    blur: 100,
                },
            ),
        ]),
        fonts: map([
            (
                "ghostty",
                AppFont {
                    size: Some(13.5),
                    family: Some("JetBrains \"Mono\"".into()),
                },
            ),
            (
                "kitty",
                AppFont {
                    size: Some(14.0),
                    family: None,
                },
            ),
        ]),
        schedule: Schedule {
            on: true,
            day: "nord".into(),
            night: "tokyo-night".into(),
            mode: Mode::Fixed,
            city: Some("Zürich".into()),
            lat: Some(47.25),
            lon: Some(-8.5),
            day_at: 6 * 60 + 5,
            night_at: 22 * 60 + 45,
            day_bar: "light bar".into(),
            night_bar: "dark".into(),
        },
        favourites: vec!["tokyo-night".into(), "nord".into()],
        next_cycles: Cycle::Favourites,
        performance: Performance {
            on: true,
            glass: false,
            bar: false,
            borders: false,
            stats: false,
        },
        windows: AppWindows::AllOnDemand,
        menu_click: MenuClick::Quick,
        reopen: Reopen::Settings,
        log: true,
        close_idle_settings: true,
        readability: Level::Strong,
        glass_lift: map([("nord", 0), ("odd name", 100)]),
        names: map([("nord", "Nörd \"2\"".to_string())]),
        pins: map([("kitty", "gruvbox-dark".to_string())]),
        herdr_frost: Some("main \"one\"".into()),
        bar_scroll: false,
        monochrome: Mono {
            greys: false,
            tint: true,
        },
        original_colours: set(&["ash", "nord"]),
    }
}

fn home() -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::fake_home(dir.path());
    fs::create_dir_all(paths.root()).unwrap();
    (dir, paths)
}

fn save(paths: &Paths, settings: Settings) {
    settings::update(paths, |s| {
        *s = settings;
        Ok(())
    })
    .unwrap();
}

fn text(paths: &Paths) -> String {
    fs::read_to_string(paths.root().join("settings.toml")).unwrap()
}

fn load(text: &str) -> anyhow::Result<Settings> {
    let (_dir, paths) = home();
    fs::write(paths.root().join("settings.toml"), text).unwrap();
    settings::load(&paths)
}

macro_rules! all_differ {
    ($full:expr; $($field:ident),* $(,)?) => {
        let Settings { $($field),* } = Settings::default();
        $(assert_ne!($full.$field, $field, stringify!($field));)*
    };
}

#[test]
fn every_setting_survives_a_save_and_a_load() {
    all_differ!(full();
        hotkey, off, welcomed, wallpapers, obsidian_ring, obsidian_dim, zed_glass, zed_strength,
        glass, fonts, schedule, favourites, next_cycles, performance, windows, menu_click, reopen,
        log, close_idle_settings, readability, glass_lift, names, pins, herdr_frost, bar_scroll,
        monochrome, original_colours,
    );
    let (_dir, paths) = home();
    save(&paths, full());
    assert!(text(&paths) == FULL, "the saved text changed");
    assert!(settings::load(&paths).unwrap() == full());
}

#[test]
fn the_defaults_keep_their_text() {
    let (_dir, paths) = home();
    save(
        &paths,
        Settings {
            welcomed: true,
            ..Settings::default()
        },
    );
    assert!(text(&paths) == DEFAULT, "the saved text changed");
    assert!(load("").unwrap() == Settings::default());
}

/// The first Zed setting was an on/off, "Glass +" was kept per theme and wallpaper, and there
/// was a Dock switch.
#[test]
fn old_forms_still_read() {
    assert_eq!(
        load("[zed]\nglass = true\n").unwrap().zed_glass,
        Glass::Blurred
    );
    assert_eq!(
        load("[zed]\nglass = false\n").unwrap().zed_glass,
        Glass::Off
    );
    let old = load(
        "dock = true\nstrong_lift = [\"nord/a.png\", \"x/y/b.png\", \"loose\", 3]\n\
         [glass_lift]\nnord = 70\n",
    )
    .unwrap();
    assert_eq!(old.glass_lift, map([("nord", 70), ("x/y", 50)]));
    assert_eq!(
        load("strong_lift = [\"nord/a.png\"]\nglass_lift = 3\n")
            .unwrap()
            .glass_lift,
        map([("nord", 50)])
    );
    assert_eq!(
        load("strong_lift = [\"nord/a.png\"]\n").unwrap().glass_lift,
        map([("nord", 50)])
    );
}

#[test]
fn wrong_types_and_numbers_out_of_range_never_stop_palette() {
    let odd = "hotkey = 3\nwelcomed = \"yes\"\nfavourites = \"nord\"\nnext_cycles = 1\nbar_scroll = 1\n\
         windows = 1\nmenu_click = 1\nreopen = 1\nclose_idle_settings = 1\nlog = 1\nreadability = 1\n\
         original_colours = 1\nmonochrome_greys = 1\nmonochrome_tint = 1\napps = 1\nwallpapers = 1\n\
         glass_lift = 1\nnames = 1\npins = 1\nherdr = 1\nobsidian = 1\nzed = 1\nglass = 1\nfonts = 1\n\
         performance = 1\nschedule = 1\n";
    assert!(load(odd).unwrap() == Settings::default());
    let s = load(
        "favourites = [\"nord\", 1]\noriginal_colours = [2, \"ash\"]\n\
         [apps]\nbat = false\nkitty = true\nzed = \"no\"\n[names]\nnord = 1\nash = \"Ash\"\n\
         [glass_lift]\na = 900\nb = -4\nc = \"x\"\n[zed]\nglass = 3\nstrength = 900\n\
         [glass.kitty]\nkind = 1\nstrength = -5\nblur = 900\n[glass.unknown]\nkind = \"nonsense\"\n\
         [fonts.kitty]\nsize = 900\nfamily = \"  \"\n[fonts.ghostty]\nsize = 13.3\n\
         [performance]\nglass = 1\nbar = false\n",
    )
    .unwrap();
    assert_eq!(s.favourites, ["nord"]);
    assert_eq!(s.original_colours, set(&["ash"]));
    assert_eq!(s.off, set(&["bat"]));
    assert_eq!(s.names, map([("ash", "Ash".to_string())]));
    assert_eq!(s.glass_lift, map([("a", 100), ("b", 0)]));
    assert_eq!((s.zed_glass, s.zed_strength), (Glass::Blurred, 100));
    let kitty = WindowGlass {
        kind: TermGlass::Own,
        strength: 0,
        blur: 100,
    };
    assert_eq!(s.glass, map([("kitty", kitty)]));
    let ghostty = AppFont {
        size: Some(13.5),
        family: None,
    };
    assert_eq!(s.fonts, map([("ghostty", ghostty)]));
    assert!(!s.performance.bar && s.performance.glass);
}

#[test]
fn a_word_palette_does_not_know_is_an_error_that_names_the_key() {
    for (text, error) in [
        (
            "hotkey = \"t\"",
            "`t`: needs at least one modifier (alt, shift, ctrl, cmd)",
        ),
        (
            "next_cycles = \"x\"",
            r#"settings.toml: next_cycles: `x`: next_cycles is "all" or "favourites""#,
        ),
        (
            "windows = \"x\"",
            "settings.toml: windows: windows is ready, on-demand or all-on-demand (not `x`)",
        ),
        (
            "menu_click = \"x\"",
            "settings.toml: menu_click: click is menu, picker or quick-switcher (not `x`)",
        ),
        (
            "reopen = \"x\"",
            "settings.toml: reopen: reopen is picker, settings or quick-switcher (not `x`)",
        ),
        (
            "readability = \"x\"",
            "settings.toml: readability: readability is off, minimal or strong (not `x`)",
        ),
        (
            "[zed]\nglass = \"x\"",
            "settings.toml: zed.glass: glass is off, blurred or clear (not `x`)",
        ),
        (
            "[glass.kitty]\nkind = \"x\"",
            "settings.toml: glass.kitty.kind: glass is own, solid, blurred, clear, liquid-glass or liquid-clear (not `x`)",
        ),
    ] {
        assert_eq!(format!("{:#}", load(text).unwrap_err()), error);
    }
}

/// With two wrong words, the first one named stays the same.
#[test]
fn the_first_error_comes_in_the_same_order() {
    let lines = [
        "hotkey = \"t\"",
        "next_cycles = \"x\"",
        "windows = \"x\"",
        "menu_click = \"x\"",
        "reopen = \"x\"",
        "readability = \"x\"",
    ];
    let tables = "\n[zed]\nglass = \"x\"\n[glass.kitty]\nkind = \"x\"\n";
    let first = |skip: &[usize], tables: &str| {
        let kept: Vec<_> = (0..lines.len())
            .filter(|i| !skip.contains(i))
            .map(|i| lines[i])
            .collect();
        format!(
            "{:#}",
            load(&format!("{}{tables}", kept.join("\n"))).unwrap_err()
        )
    };
    assert!(first(&[], tables).starts_with("`t`"));
    assert!(first(&[0], tables).starts_with("settings.toml: zed.glass"));
    assert!(
        first(&[0], "\n[glass.kitty]\nkind = \"x\"\n").starts_with("settings.toml: glass.kitty")
    );
    assert!(first(&[0], "").starts_with("settings.toml: next_cycles"));
    assert!(first(&[0, 1], "").starts_with("settings.toml: windows"));
    assert!(first(&[0, 1, 2], "").starts_with("settings.toml: menu_click"));
    assert!(first(&[0, 1, 2, 3], "").starts_with("settings.toml: reopen"));
    assert!(first(&[0, 1, 2, 3, 4], "").starts_with("settings.toml: readability"));
}
