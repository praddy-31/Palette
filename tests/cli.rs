//! End-to-end: run the real `palette` binary against a temporary fake home, and the
//! SketchyBar item, `prev`, `hotkey` and thumbnails.

mod common;

use std::fs;
use std::process::Command;

use common::{Home, bundled};

#[test]
fn fresh_install_lists_bundled_themes_and_has_no_current() {
    let home = Home::new();
    let list = home.ok(&["list"]);
    for name in ["catppuccin-mocha", "gruvbox-dark", "tokyo-night"] {
        assert!(list.contains(name), "{list}");
    }
    assert!(!list.contains('*'));
    assert!(home.ok(&["current"]).contains("none"));
}

#[test]
fn list_and_catalog_find_themes_by_look() {
    // 12c: words narrow the list; every word must match.
    let home = Home::new();
    let warm = home.ok(&["list", "warm", "dark"]);
    assert!(warm.contains("gruvbox-dark"), "{warm}");
    assert!(!warm.contains("tokyo-night"), "{warm}");
    assert!(!warm.contains("catppuccin-latte"), "{warm}");
    let light = home.ok(&["list", "light"]);
    assert!(
        light.contains("catppuccin-latte") && !light.contains("gruvbox-dark"),
        "{light}"
    );
    assert!(home.ok(&["list", "tokyo"]).contains("tokyo-night"));
    let cat = home.ok(&["catalog", "purple"]);
    assert!(
        cat.lines().filter(|l| l.contains(" by ")).count() > 3,
        "{cat}"
    );

    // 12b: the inspection sheet, one offline page.
    let file = home.path("themes.html");
    let out = home.ok(&["catalog", "--sheet", file.to_str().unwrap()]);
    assert!(out.contains("112 themes"), "{out}");
    let page = fs::read_to_string(&file).unwrap();
    assert!(page.contains("function tinyDesktop") && page.contains("purple-moon"));
}

#[test]
fn set_writes_files_and_marks_current() {
    let home = Home::new();
    let out = home.ok(&["set", "tokyo-night"]);
    assert!(out.contains("Switched to tokyo-night"), "{out}");
    assert!(out.contains("+ ghostty.conf"), "{out}");

    assert_eq!(home.ok(&["current"]).trim(), "tokyo-night");
    assert!(home.ok(&["list"]).contains("* tokyo-night"));
    assert!(
        home.current_file("borders.sh")
            .contains("ACTIVE_COLOR=0xff7aa2f7")
    );
}

#[test]
fn dry_run_writes_nothing_but_reports_changes() {
    let home = Home::new();
    let out = home.ok(&["set", "gruvbox-dark", "--dry-run"]);
    assert!(out.contains("dry run"), "{out}");
    assert!(!home.palette_dir().exists(), "dry run created files");

    home.ok(&["set", "gruvbox-dark"]);
    let out = home.ok(&["set", "gruvbox-dark", "--dry-run"]);
    assert!(out.contains("= kitty.conf"), "{out}");
    let out = home.ok(&["set", "tokyo-night", "--dry-run"]);
    assert!(out.contains("~ kitty.conf"), "{out}");
    assert_eq!(home.ok(&["current"]).trim(), "gruvbox-dark");
}

#[test]
fn next_cycles_alphabetically_and_wraps() {
    let home = Home::new();
    home.ok(&["next"]);
    assert_eq!(home.ok(&["current"]).trim(), "catppuccin-latte");
    home.ok(&["set", "vantablack"]);
    let seen: Vec<String> = (0..3)
        .map(|_| {
            home.ok(&["next"]);
            home.ok(&["current"]).trim().to_string()
        })
        .collect();
    assert_eq!(seen, ["white", "catppuccin-latte", "catppuccin-mocha"]);
}

#[test]
fn user_theme_shadows_bundled_and_light_mode_file_works() {
    let home = Home::new();
    let dir = home.add_theme(
        "tokyo-night",
        &bundled("tokyo-night").replace("#7aa2f7", "#8ab2f9"),
    );
    fs::write(dir.join("light.mode"), "").unwrap();
    home.ok(&["set", "tokyo-night"]);
    assert!(
        home.ok(&["list"])
            .contains("tokyo-night              yours ")
    );
    let sb = home.current_file("sketchybar.sh");
    assert!(sb.contains("ACCENT=0xff8ab2f9"), "{sb}");
    assert!(sb.contains("PALETTE_MODE=\"light\""), "{sb}");
}

#[test]
fn static_override_is_copied_verbatim() {
    let home = Home::new();
    let dir = home.add_theme("custom", &bundled("tokyo-night"));
    fs::write(dir.join("kitty.conf"), "# hand tuned\n").unwrap();
    let out = home.ok(&["set", "custom"]);
    assert!(
        out.contains("kitty.conf") && out.contains("from theme folder"),
        "{out}"
    );
    assert_eq!(home.current_file("kitty.conf"), "# hand tuned\n");
    assert!(home.current_file("ghostty.conf").contains("palette = 0="));
}

#[test]
fn invalid_theme_lists_every_problem_and_changes_nothing() {
    let home = Home::new();
    home.ok(&["set", "tokyo-night"]);
    let broken = bundled("tokyo-night")
        .replace("accent = \"#7aa2f7\"", "accent = \"blue\"")
        .replace("magenta = \"#ad8ee6\"\n", "");
    home.add_theme("broken", &broken);

    let err = home.fails(&["set", "broken"]);
    assert!(err.contains("theme `broken` is invalid"), "{err}");
    assert!(err.contains("`accent` = \"blue\" is not #RRGGBB"), "{err}");
    assert!(err.contains("missing key `magenta`"), "{err}");
    assert_eq!(home.ok(&["current"]).trim(), "tokyo-night");
}

#[test]
fn unknown_theme_and_unsafe_names_are_rejected() {
    let home = Home::new();
    assert!(
        home.fails(&["set", "nope"])
            .contains("no theme named `nope`")
    );
    assert!(
        home.fails(&["set", "../../etc"])
            .contains("invalid theme name")
    );
}

#[test]
fn unknown_keys_only_warn() {
    let home = Home::new();
    home.add_theme(
        "extra",
        &format!("{}\nsparkle = \"#ffffff\"\n", bundled("tokyo-night")),
    );
    let out = home.run(&["set", "extra"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("warning: unknown key `sparkle`"));
}

/// Every command shows up once in the "Commands by job" list under `--help`, so a new command
/// can't be left out of it.
#[test]
fn help_lists_every_command_by_job() {
    let home = common::Home::new();
    let help = home.ok(&["--help"]);
    let (commands, rest) = help.split_once("Options:").unwrap();
    let names: Vec<&str> = commands
        .lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1)
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| *n != "help")
        .collect();
    let by_job = rest.split_once("Commands by job:").unwrap().1;
    let listed: Vec<&str> = by_job
        .lines()
        .skip(1) // the rest of the heading's line
        .take_while(|l| !l.trim().is_empty())
        .filter_map(|l| l.get(19..))
        .flat_map(|l| l.split(", "))
        .map(str::trim)
        .collect();
    for name in &names {
        let times = listed.iter().filter(|n| *n == name).count();
        assert_eq!(
            times, 1,
            "`{name}` is listed {times} times under Commands by job"
        );
    }
    assert!(names.len() > 30, "{names:?}");
}

/// A search that finds nothing says so; piped output carries no colour codes.
#[test]
fn empty_searches_say_so_and_pipes_get_plain_text() {
    let home = Home::new();
    let out = home.run(&["list", "purpel"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("No theme matches `purpel`"));
    let out = home.run(&["catalog", "zzzz"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("No theme matches `zzzz`"));
    let catalog = home.ok(&["catalog"]);
    assert!(catalog.contains("aetheria"), "{catalog}");
    assert!(!catalog.contains('\x1b'), "colour codes in a pipe");
    assert!(!home.ok(&["list"]).contains('\x1b'));
}

#[test]
fn a_bad_setting_names_the_file_and_key_and_doctor_shows_it() {
    let home = Home::new();
    home.write(
        ".config/palette/settings.toml",
        "[glass.kitty]\nkind = \"sparkly\"\n",
    );
    let out = home.run(&["set", "tokyo-night"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("settings.toml: glass.kitty.kind"), "{err}");
    let doctor = String::from_utf8_lossy(&home.run(&["doctor"]).stdout).into_owned();
    assert!(
        doctor.contains("settings.toml: glass.kitty.kind"),
        "{doctor}"
    );
}

const RC: &str = "#!/bin/bash\nPILL=0xf0292e42\nBLUE=0xff7aa2f7\n\n\
                  sketchybar --add item clock right\n\nsketchybar --update\n";

fn bar() -> Home {
    let home = Home::new();
    home.write(".config/sketchybar/sketchybarrc", RC);
    home.ok(&["set", "tokyo-night"]);
    home
}

#[test]
fn bar_item_and_colours_share_sketchybarrc() {
    let home = bar();
    home.ok(&["init"]);
    let rc = home.read(".config/sketchybar/sketchybarrc");
    // Colours right after the colour block, the item just before --update.
    let colours = rc.find("current/sketchybar.sh").unwrap();
    let item = rc.find("current/sketchybar-item.sh").unwrap();
    let update = rc.find("sketchybar --update").unwrap();
    assert!(colours < item && item < update, "{rc}");
    assert!(
        home.current_file("sketchybar-item.sh")
            .contains("label=\"tokyo-night\"")
    );

    // Both count as wired; a second init changes nothing.
    let out = home.ok(&["init"]);
    for target in ["sketchybar ", "sketchybar-item "] {
        let line = out
            .lines()
            .find(|l| l.trim_start().starts_with(target))
            .unwrap();
        assert!(line.contains("already wired"), "{out}");
    }
    assert!(!out.contains("backed up"), "{out}");

    home.ok(&["init", "--remove"]);
    assert_eq!(home.read(".config/sketchybar/sketchybarrc"), RC);
}

#[test]
fn bar_item_script_is_valid_bash() {
    let home = bar();
    let out = Command::new("bash")
        .arg("-n")
        .arg(home.palette_dir().join("current/sketchybar-item.sh"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn prev_wraps_around() {
    let home = Home::new();
    home.ok(&["prev"]);
    assert_eq!(home.ok(&["current"]).trim(), "white");
    home.ok(&["prev"]);
    assert_eq!(home.ok(&["current"]).trim(), "vantablack");
    home.ok(&["set", "catppuccin-latte"]);
    home.ok(&["prev"]);
    assert_eq!(home.ok(&["current"]).trim(), "white");
}

#[test]
fn hotkey_setting() {
    let home = Home::new();
    assert_eq!(home.ok(&["hotkey"]).trim(), "alt+shift+t");
    assert!(
        home.ok(&["hotkey", "Option-Shift-P"])
            .contains("alt+shift+p")
    );
    assert_eq!(home.ok(&["hotkey"]).trim(), "alt+shift+p");
    assert!(home.fails(&["hotkey", "p"]).contains("modifier"));
    assert!(
        home.read(".config/palette/settings.toml")
            .contains("hotkey = \"alt+shift+p\"")
    );
}

#[test]
fn thumbnails_are_cached_small_jpegs() {
    let home = Home::new();
    let paths = palette::Paths::fake_home(home.dir.path());
    let theme = palette::theme::load(&paths, "nord").unwrap();
    assert_eq!(palette::thumbs::thumbnail(&paths, &theme).unwrap(), None);

    // A real 1200×600 PNG, written with Palette's own image code (`sips` on
    // macOS, the image crate on Linux).
    let big = home.path("big.png");
    let mut picture = palette::pixels::Image::new(1200, 600);
    picture.rgb.iter_mut().for_each(|p| *p = [40, 80, 160]);
    palette::pixels::write(&big, &picture).unwrap();
    home.ok(&["bg", "add", "--theme", "nord", big.to_str().unwrap()]);
    let theme = palette::theme::load(&paths, "nord").unwrap();
    let thumb = palette::thumbs::thumbnail(&paths, &theme).unwrap().unwrap();
    let head = std::fs::read(&thumb).unwrap();
    assert_eq!(&head[..2], b"\xff\xd8", "a JPEG");
    let small = palette::pixels::read(&thumb, None).unwrap();
    assert_eq!((small.width, small.height), (480, 240));
    // Second call hits the cache.
    assert_eq!(
        palette::thumbs::thumbnail(&paths, &theme).unwrap(),
        Some(thumb)
    );
}

#[test]
fn bg_set_and_remove_by_name() {
    let home = Home::new();
    home.ok(&["set", "nord"]);
    let a = home.write("Pictures/a.png", "png");
    let b = home.write("Pictures/b.png", "png");
    home.ok(&["bg", "add", a.to_str().unwrap(), b.to_str().unwrap()]);
    assert!(home.ok(&["bg", "set", "b.png"]).contains("b.png"));
    assert!(home.ok(&["bg", "list"]).contains("* "));
    assert!(
        home.fails(&["bg", "set", "../../etc/passwd"])
            .contains("no wallpaper named")
    );
    home.ok(&["bg", "remove", "a.png"]);
    assert!(!home.ok(&["bg", "list"]).contains("a.png"));
    assert!(a.is_file(), "the original stays");
}
