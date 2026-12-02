//! What the words on the command line mean: pill colours, sides, `KEY=VALUE`, shortcuts, fonts.

mod common;

use common::{Home, bar_home};

fn bar(home: &Home) -> palette::desktop::bar::Bar {
    toml::from_str(&home.read(".config/palette/desktop/bar.toml")).unwrap()
}

/// The colour and opacity of the pill that holds `item`.
fn look(home: &Home, item: &str) -> (String, Option<u8>) {
    let bar = bar(home);
    let pill = &bar.pills[bar.find_pill(item).unwrap()];
    (pill.colour.clone(), pill.opacity)
}

fn hidden(home: &Home, item: &str) -> bool {
    let bar = bar(home);
    let mut items = bar.pills.iter().flat_map(|p| &p.items);
    items.find(|i| i.kind == item).unwrap().hide_in_performance
}

fn error(home: &Home, args: &[&str]) -> String {
    home.fails(args).trim_end().to_string()
}

#[test]
fn a_pill_colour_and_opacity_each_have_a_word_for_the_bars_own() {
    let home = bar_home();
    let colour = |args: &[&str]| {
        home.ok(&[&["desktop", "bar", "colour", "habits"], args].concat());
        look(&home, "habits")
    };
    assert_eq!(
        colour(&["red", "--opacity", "80"]),
        ("red".into(), Some(80))
    );
    assert_eq!(colour(&["none"]), ("none".into(), Some(80)));
    assert_eq!(colour(&["bar"]), (String::new(), Some(80)));
    assert_eq!(colour(&["blue", "--opacity", "bar"]), ("blue".into(), None));
    for (opacity, why) in [
        ("x", "invalid digit found in string"),
        ("300", "number too large to fit in target type"),
    ] {
        assert_eq!(
            error(
                &home,
                &[
                    "desktop",
                    "bar",
                    "colour",
                    "habits",
                    "red",
                    "--opacity",
                    opacity
                ]
            ),
            format!("error: `{opacity}`: an opacity 0 to 100: {why}")
        );
    }
    assert_eq!(look(&home, "habits"), ("blue".into(), None));
}

#[test]
fn every_item_of_a_kind_hides_but_never_the_theme_pill() {
    let home = bar_home();
    home.ok(&["desktop", "bar", "hide", "cpu", "on"]);
    assert!(hidden(&home, "cpu") && !hidden(&home, "habits"));
    home.ok(&["desktop", "bar", "hide", "cpu", "off"]);
    assert!(!hidden(&home, "cpu"));
    for item in ["palette", "sparkle"] {
        assert_eq!(
            error(&home, &["desktop", "bar", "hide", item, "on"]),
            format!("error: the bar has no `{item}` (palette desktop bar pills)")
        );
    }
}

#[test]
fn centre_is_a_side_in_british_spelling_too() {
    let home = bar_home();
    home.ok(&["desktop", "bar", "add", "minimal"]);
    home.ok(&["desktop", "bar", "add", "info", "--side", "centre"]);
    let bar = bar(&home);
    assert_eq!(bar.pills[bar.find_pill("cpu").unwrap()].side, "center");
    home.ok(&["desktop", "bar", "move", "cpu", "left"]);
    home.ok(&["desktop", "bar", "move", "cpu", "centre"]);
    assert!(
        home.ok(&["desktop", "bar", "pills"])
            .contains("center  cpu")
    );
}

/// The app sends the whole bar with the fields changed; the files come out the same.
#[cfg(target_os = "macos")]
#[test]
fn the_app_and_the_command_line_write_the_same_bar() {
    use palette::desktop::{self, Tool, bar::Bar};
    let (cli, app) = (bar_home(), bar_home());
    for args in [
        &["colour", "habits", "red", "--opacity", "80"][..],
        &["colour", "palette", "none"],
        &["hide", "cpu", "on"],
    ] {
        cli.ok(&[&["desktop", "bar"], args].concat());
    }
    let paths = palette::Paths::fake_home(app.dir.path());
    let mut bar: Bar = desktop::load(&paths, Tool::Bar).unwrap();
    let habits = bar.find_pill("habits").unwrap();
    (bar.pills[habits].colour, bar.pills[habits].opacity) = ("red".into(), Some(80));
    let theme = bar.find_pill("palette").unwrap();
    bar.pills[theme].colour = "none".into();
    for item in bar.pills.iter_mut().flat_map(|p| &mut p.items) {
        item.hide_in_performance |= item.kind == "cpu";
    }
    desktop::set(&paths, Tool::Bar, toml::Value::try_from(&bar).unwrap()).unwrap();
    for file in [
        ".config/palette/desktop/bar.toml",
        ".config/sketchybar/sketchybarrc",
    ] {
        let read = |home: &Home| {
            home.read(file)
                .replace(home.dir.path().to_str().unwrap(), "HOME")
        };
        assert!(read(&cli) == read(&app), "{file} differs");
    }
}

#[test]
fn a_shortcut_runs_the_commands_between_semicolons() {
    let home = Home::new();
    home.write(
        ".aerospace.toml",
        include_str!("fixtures/aerospace-owner.toml"),
    );
    home.ok(&["set", "nord"]);
    let windows = |args: &[&str]| home.ok(&[&["desktop", "windows"], args].concat());
    windows(&["apply"]);
    let runs = |mode: &str, key: &str| -> Vec<Vec<String>> {
        let w: palette::desktop::windows::Windows =
            toml::from_str(&home.read(".config/palette/desktop/windows.toml")).unwrap();
        let list = w.shortcuts.unwrap().into_iter();
        list.filter(|s| s.mode == mode && s.key == key)
            .map(|s| s.run)
            .collect()
    };
    windows(&["bind", "alt-x", "focus", "left", ";;", "move", "right;"]);
    assert_eq!(runs("main", "alt-x"), [["focus left", "move right"]]);
    // The same key in the same mode is replaced; another mode is its own.
    windows(&["bind", "alt-x", "close"]);
    windows(&["bind", "--mode", "service", "alt-x", "reload-config"]);
    assert_eq!(runs("main", "alt-x"), [["close"]]);
    assert_eq!(runs("service", "alt-x"), [["reload-config"]]);
    windows(&["unbind", "alt-x"]);
    assert!(runs("main", "alt-x").is_empty());
    assert_eq!(runs("service", "alt-x"), [["reload-config"]]);
    assert_eq!(
        error(&home, &["desktop", "windows", "unbind", "alt-x"]),
        "error: alt-x isn't a shortcut in main mode"
    );
    for args in [&["bind", "alt-x", "close"][..], &["unbind", "alt-x"]] {
        assert_eq!(
            error(&home, &[&["desktop", "bar"], args].concat()),
            "error: shortcuts are AeroSpace's: palette desktop windows bind …"
        );
    }
}

#[test]
fn pairs_are_split_at_the_first_equals_sign_and_trimmed() {
    let home = bar_home();
    home.ok(&["desktop", "bar", "set", " height = 28 "]);
    assert_eq!(bar(&home).height, 28);
    assert_eq!(
        error(&home, &["desktop", "bar", "set", "height"]),
        "error: `height`: write it as KEY=VALUE"
    );
    // All of them are read before any is used.
    assert_eq!(
        error(&home, &["desktop", "bar", "set", "sparkle=1", "height"]),
        "error: `height`: write it as KEY=VALUE"
    );
    assert!(
        home.ok(&["colours", "tokyo-night", "--set", " accent = #112233 "])
            .contains("tokyo-night: accent = #112233")
    );
    assert_eq!(
        error(&home, &["colours", "tokyo-night", "--set", "accent"]),
        "error: `accent`: write it as KEY=#RRGGBB"
    );
}

#[test]
fn macos_settings_are_checked_one_pair_at_a_time() {
    let home = Home::new();
    let set = |pairs: &[&str]| error(&home, &[&["desktop", "macos", "set"], pairs].concat());
    assert_eq!(
        set(&["dock_autohide"]),
        "error: `dock_autohide`: write it as KEY=VALUE"
    );
    assert_eq!(
        set(&["sparkle =1", "dock_autohide"]),
        "error: `sparkle ` is not a macos setting (see `palette desktop macos`)"
    );
    assert_eq!(set(&["dock_size = 900"]), "error: dock_size is 16 to 128");
    assert_eq!(
        set(&["dock_position=top"]),
        "error: dock_position is bottom, left or right"
    );
    assert!(set(&["dock_autohide=maybe"]).contains("invalid type: string \"maybe\""));
}

#[test]
fn a_font_part_is_given_back_with_yours_or_clear() {
    let home = Home::new();
    home.ok(&["set", "nord"]);
    let font = |args: &[&str]| home.ok(&[&["font"], args].concat()).trim_end().to_string();
    assert_eq!(
        font(&["Ghostty", "--size", "13.3", "--family", "JetBrains Mono"]),
        "ghostty font: size 13.5 pt, family JetBrains Mono"
    );
    assert_eq!(
        font(&["ghostty", "--size", "YOURS"]),
        "ghostty font: size yours, family JetBrains Mono"
    );
    assert_eq!(
        font(&["ghostty", "--size", "14", "--family", "Yours"]),
        "ghostty font: size 14 pt, family yours"
    );
    assert_eq!(font(&["ghostty"]), "ghostty font: size 14 pt, family yours");
    assert_eq!(
        font(&["ghostty", "--clear"]),
        "ghostty font: size yours, family yours"
    );
    assert_eq!(
        error(&home, &["font", "ghostty", "--size", "big"]),
        "error: a size is a number of points, like 14"
    );
    assert_eq!(
        error(&home, &["font", "ghostty", "--size", "2"]),
        "error: a font size goes from 6 to 48 points"
    );
}

fn setting(home: &Home, key: &str) -> String {
    let text = home.read(".config/palette/settings.toml");
    let start = format!("{key} = ");
    let line = text.lines().find(|l| l.starts_with(&start));
    line.unwrap()[start.len()..].to_string()
}

/// clap's error for a word outside `allowed`.
fn refused(home: &Home, args: &[&str], allowed: &str) {
    let err = error(home, &[args, &["maybe"]].concat());
    assert!(
        err.starts_with("error: invalid value 'maybe' for ")
            && err.contains(&format!("[possible values: {allowed}]")),
        "{args:?}: {err}"
    );
}

#[test]
fn on_and_off_flags_set_their_setting() {
    let home = Home::new();
    home.ok(&["set", "nord"]);
    for (args, key) in [
        (&["ui", "--close-idle-settings"][..], "close_idle_settings"),
        (&["check", "nord", "--greys"], "monochrome_greys"),
        (&["check", "nord", "--tint"], "monochrome_tint"),
        (&["fav", "scroll"], "bar_scroll"),
        (&["log"], "log"),
    ] {
        for (word, value) in [("on", "true"), ("off", "false"), ("on", "true")] {
            home.run(&[args, &[word]].concat()); // `check` fails when a pair is low
            assert_eq!(setting(&home, key), value, "{args:?} {word}");
        }
        let allowed = if args == ["log"] {
            "on, off, show"
        } else {
            "on, off"
        };
        refused(&home, args, allowed);
        // `yes` and `true` are other flags' words.
        assert!(!home.run(&[args, &["yes"]].concat()).status.success());
    }
    // Left out, a flag changes nothing.
    home.ok(&["ui", "--status"]);
    home.run(&["check", "nord"]);
    home.ok(&["fav", "scroll"]);
    home.ok(&["log"]);
    for key in [
        "close_idle_settings",
        "monochrome_tint",
        "bar_scroll",
        "log",
    ] {
        assert_eq!(setting(&home, key), "true", "{key}");
    }
}

#[test]
fn original_colours_go_on_and_off() {
    let home = Home::new();
    home.ok(&["set", "nord"]);
    home.run(&["check", "nord", "--original", "on"]);
    assert_eq!(setting(&home, "original_colours"), "[\"nord\"]");
    home.run(&["check", "--original", "off"]);
    assert_eq!(setting(&home, "original_colours"), "[]");
    refused(&home, &["check", "--original"], "on, off");
}

#[test]
fn hiding_takes_on_or_off() {
    refused(&bar_home(), &["desktop", "bar", "hide", "cpu"], "on, off");
}

#[test]
fn frost_is_the_herdr_apps_and_takes_on_or_off() {
    let home = Home::new();
    refused(&home, &["glass", "herdr-app", "--frost"], "on, off");
    for word in ["on", "off"] {
        assert_eq!(
            error(&home, &["glass", "kitty", "--frost", word]),
            "error: --frost is the Herdr app's (its blur lives in a layout)"
        );
    }
    // Herdr itself isn't asked in a fake home; `on` sets the glass it needs first.
    home.run(&["glass", "herdr-app", "--frost", "off"]);
    assert!(!home.palette_dir().join("settings.toml").exists());
    home.run(&["glass", "herdr-app", "--frost", "on"]);
    assert_eq!(setting(&home, "kind"), "\"clear\"");
}

#[test]
fn performance_goes_on_off_and_toggles() {
    let home = Home::new();
    for (word, on) in [
        ("on", true),
        ("toggle", false),
        ("toggle", true),
        ("off", false),
    ] {
        let out = home.ok(&["performance", word]);
        let state = if on { "on" } else { "off" };
        assert!(
            out.starts_with(&format!("Performance mode: {state} (glass on, ")),
            "{word}: {out}"
        );
    }
    refused(&home, &["performance"], "on, off, toggle");
    // Its parts, and Obsidian's, take more words.
    assert!(
        home.ok(&["performance", "--glass", "no", "--bar", "false"])
            .contains("(glass off, bar off, borders on")
    );
    let err = error(&home, &["performance", "--glass", "maybe"]);
    assert!(err.contains("`maybe`: use on or off"), "{err}");
}

#[test]
fn the_log_shows_its_lines() {
    let home = Home::new();
    home.ok(&["log", "on"]);
    home.ok(&["set", "nord"]);
    home.ok(&["set", "tokyo-night"]);
    assert_eq!(home.ok(&["log", "show"]).lines().count(), 2);
    assert_eq!(home.ok(&["log", "-n", "1"]).lines().count(), 1);
    assert!(home.ok(&["log"]).starts_with("Log: on ("));
    // Lines with `off` still switch it off.
    assert!(
        home.ok(&["log", "off", "-n", "1"])
            .starts_with("Log: off (")
    );
}

#[test]
fn a_theme_left_out_is_the_active_one() {
    let home = Home::new();
    let image = home.dir.path().join("a.png");
    std::fs::write(&image, "a picture").unwrap();
    let image = image.to_str().unwrap();
    for args in [
        &["bg", "add", image][..],
        &["bg", "set", "a.png"],
        &["bg", "default", "a.png"],
        &["bg", "generate", "mesh"],
    ] {
        assert!(
            error(&home, args).starts_with("error: no theme is active yet"),
            "{args:?}"
        );
    }
    assert_eq!(
        error(&home, &["colours"]),
        "error: no theme is active yet: name one (`palette colours <theme>`)"
    );
    assert_eq!(
        error(&home, &["check"]),
        "error: no theme is active yet: name one (`palette check <theme>`)"
    );
    assert_eq!(
        error(&home, &["check", "--glass-lift", "3"]),
        "error: no theme is active yet: name one"
    );
    home.ok(&["set", "nord"]);
    assert!(home.ok(&["bg", "add", image]).contains(" to nord ("));
    assert!(
        home.ok(&["bg", "add", image, "--theme", "tokyo-night"])
            .contains(" to tokyo-night (")
    );
    assert!(home.ok(&["colours"]).starts_with("nord ("));
    assert!(
        home.ok(&["colours", "tokyo-night"])
            .starts_with("tokyo-night (")
    );
    assert!(error(&home, &["bg", "add", image, "--theme", "sparkle"]).contains("sparkle"));
}

#[test]
fn a_new_theme_is_light_or_dark_as_asked() {
    let home = Home::new();
    let image = home.dir.path().join("a.png");
    let mut pixels = palette::pixels::Image::new(40, 30);
    for (i, p) in pixels.rgb.iter_mut().enumerate() {
        *p = [30 + (i % 40) as u8, 40 + (i / 40) as u8, 70];
    }
    palette::pixels::write(&image, &pixels).unwrap();
    let image = image.to_str().unwrap();
    home.ok(&["bg", "library", "add", image]);
    for (flag, word) in [
        (Some("--light"), "light"),
        (Some("--dark"), "dark"),
        (None, "dark"),
    ] {
        let args = ["new", "x", "--from-wallpaper", image, "--dry-run"];
        let out = home.ok(&[&args[..], flag.as_slice()].concat());
        assert!(out.contains(&format!("\n{word} theme, ")), "{flag:?}");
        let name = format!("made{}", flag.unwrap_or_default());
        let args = ["bg", "library", "new-theme", "a.png", &name];
        let out = home.ok(&[&args[..], flag.as_slice()].concat());
        assert!(out.starts_with(&format!("Saved {name} ({word}, ")), "{out}");
    }
    for args in [
        &["new", "x", "--from-wallpaper", image][..],
        &["bg", "library", "new-theme", "a.png", "y"],
    ] {
        let err = error(&home, &[args, &["--light", "--dark"]].concat());
        assert!(err.contains("cannot be used with"), "{err}");
    }
}
