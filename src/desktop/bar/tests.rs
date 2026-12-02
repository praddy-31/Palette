use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;

use super::icons::{check_icon, icons_script};
use super::*;

const OWNER: &str = include_str!("../../../tests/fixtures/sketchybarrc-owner");

fn home(rc: Option<&str>) -> (tempfile::TempDir, Paths) {
    let h = tempfile::tempdir().unwrap();
    let paths = Paths::fake_home(h.path());
    if let Some(rc) = rc {
        let dir = paths.config_home().join("sketchybar/plugins");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.parent().unwrap().join("sketchybarrc"), rc).unwrap();
        fs::write(
            dir.join("widgets.sh"),
            "LOCATION=\"Springfield\"   # a city\nUNITS=\"F\"\n",
        )
        .unwrap();
    }
    (h, paths)
}

#[test]
fn the_default_is_valid() {
    Bar::default().validate().unwrap();
}

#[test]
fn imports_the_owners_bar_as_the_default() {
    let (_h, paths) = home(Some(OWNER));
    let (bar, warnings) = import(&paths);
    assert!(warnings.is_empty(), "{warnings:?}");
    let kinds = |b: &Bar| -> Vec<(String, Vec<String>)> {
        b.pills
            .iter()
            .map(|p| {
                (
                    p.side.clone(),
                    p.items.iter().map(|i| i.kind.clone()).collect(),
                )
            })
            .collect()
    };
    assert_eq!(kinds(&bar), kinds(&Bar::default()));
    let weather = bar
        .pills
        .iter()
        .flat_map(|p| &p.items)
        .find(|i| i.kind == "weather")
        .unwrap();
    assert_eq!(
        (weather.location.as_str(), weather.units.as_str()),
        ("Springfield", "F")
    );
    // Clicks equal to the defaults stay default, so they follow later improvements.
    assert!(
        bar.pills
            .iter()
            .flat_map(|p| &p.items)
            .all(|i| i.click.is_empty()),
        "{bar:?}"
    );
    assert_eq!(
        (bar.height, bar.y_offset, bar.pill.corner_radius),
        (36, 4, 14)
    );
}

#[test]
fn unknown_items_are_listed() {
    let rc = format!("{OWNER}\nsketchybar --add item mail right --add bracket mail_pill mail\n");
    let (_h, paths) = home(Some(&rc));
    let (_, warnings) = import(&paths);
    assert!(
        warnings.iter().any(|w| w.contains("`mail`")),
        "{warnings:?}"
    );
}

#[test]
#[cfg(target_os = "macos")] // the Mac's targets / CoreText fonts
fn renders_a_bar_that_reads_well() {
    let (_h, paths) = home(None);
    let mut bar = Bar::default();
    bar.pills.push(Pill {
        side: "right".into(),
        items: vec![Item {
            kind: "link".into(),
            label: "Mail".into(),
            click: "open -a 'Mail'".into(),
            ..Item::default()
        }],
        ..Pill::default()
    });
    bar.validate().unwrap();
    let files = render(&paths, &bar).unwrap();
    let rc = &files[0].text;
    assert!(files[0].executable);
    assert!(files.iter().any(|f| f.path.ends_with("bar/stats.sh")));
    // Colours by theme name; the theme file is sourced first.
    assert!(
        rc.contains("background.color=${C_selection/#0xff/0xf0}"),
        "{rc}"
    );
    assert!(rc.contains("current/sketchybar.sh"));
    // Counts as wired for both Palette targets.
    for target in ["sketchybar", "sketchybar-item"] {
        let block = crate::wiring::palette_block(&paths, target).unwrap();
        assert!(
            crate::wiring::has_block(rc, block.lines().nth(1).unwrap()),
            "{target}"
        );
    }
    // Events before their subscribers; one stats script for all eight.
    assert!(
        rc.find("--add event aerospace_workspace_change").unwrap()
            < rc.find("space_dispatcher").unwrap()
    );
    assert!(rc.contains("STATS=\"cpu gpu temp pwr mem disk vpn net\""));
    // Right side, right to left: the clock first, the link (rightmost pill) before it.
    assert!(
        rc.find("--add item link.1 right").unwrap() < rc.find("--add item clock right").unwrap()
    );
    assert!(rc.contains("click_script='open -a '\\''Mail'\\'''"), "{rc}");
    assert!(rc.contains("pill pill.left.0 space.1 space.2 space.3 space.4 space.5"));
    assert!(rc.trim_end().ends_with("sketchybar --update"));
    // bash can read it.
    let check = std::process::Command::new("bash")
        .arg("-n")
        .arg("-c")
        .arg(rc)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn the_scripts_parse() {
    for (name, text) in SCRIPTS {
        if name.ends_with(".js") && !cfg!(target_os = "macos") {
            continue; // osacompile is macOS's
        }
        // JXA (nowplaying.js) compiles with osascript's own compiler, without running it.
        let check = if name.ends_with(".js") {
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join(name);
            fs::write(&src, text).unwrap();
            std::process::Command::new("osacompile")
                .args(["-l", "JavaScript", "-o"])
                .arg(dir.path().join("x.scpt"))
                .arg(&src)
                .output()
                .unwrap()
        } else {
            std::process::Command::new("bash")
                .arg("-n")
                .arg("-c")
                .arg(text)
                .output()
                .unwrap()
        };
        assert!(
            check.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&check.stderr)
        );
    }
}

#[test]
fn refuses_bad_settings() {
    let item = |i: Item| Bar {
        pills: vec![Pill {
            side: "left".into(),
            items: vec![i],
            ..Pill::default()
        }],
        ..Bar::default()
    };
    let bad = [
        Bar {
            height: 4,
            ..Bar::default()
        },
        Bar {
            font: "x\"; rm -rf".into(),
            ..Bar::default()
        },
        Bar {
            icon_colour: "sparkle".into(),
            ..Bar::default()
        },
        item(Item {
            kind: "clock".into(),
            format: "$(rm)".into(),
            ..Item::default()
        }),
        item(Item {
            kind: "weather".into(),
            location: "x'; rm".into(),
            ..Item::default()
        }),
        item(Item {
            kind: "link".into(),
            ..Item::default()
        }),
        item(Item {
            kind: "nope".into(),
            ..Item::default()
        }),
        Bar {
            pills: vec![Pill {
                side: "left".into(),
                items: vec![Item::of(KindId::Clock), Item::of(KindId::Clock)],
                ..Pill::default()
            }],
            ..Bar::default()
        },
    ];
    for b in bad {
        assert!(b.validate().is_err(), "{b:?}");
    }
}

#[test]
fn the_theme_pill_goes_where_you_put_it() {
    let (_h, paths) = home(None);
    let rc = |bar: &Bar| render(&paths, bar).unwrap().remove(0).text;
    let palette = || Pill {
        side: "left".into(),
        items: vec![Item::of(KindId::Palette)],
        ..Pill::default()
    };
    // After the workspaces, on the left: moved after the last item added.
    let mut bar = Bar::default();
    bar.pills
        .retain(|p| !p.items.iter().any(|i| i.kind == "palette"));
    bar.pills.insert(1, palette());
    bar.validate().unwrap();
    let text = rc(&bar);
    assert!(text.contains("--set palette position=left"), "{text}");
    assert!(
        text.contains("--move palette_gap after space_dispatcher --move palette after palette_gap"),
        "{text}"
    );
    // First on the left: before the next pill's gap, with no gap of its own.
    bar.pills.remove(1);
    bar.pills.insert(0, palette());
    let text = rc(&bar);
    assert!(text.contains("--move palette before gap.left.1"), "{text}");
    assert!(text.contains("palette_gap width=0"), "{text}");
    // Off: removed.
    bar.pills.remove(0);
    assert!(rc(&bar).contains("--remove palette_pill"));
}

#[test]
#[cfg(target_os = "macos")] // the Mac's targets / CoreText fonts
fn fonts_that_dont_exist_are_named() {
    let bar = Bar {
        font: "Helvetica".into(),
        font_style: "Heavy".into(),
        ..Bar::default()
    };
    let w = font_warnings(&bar);
    assert!(
        w[0].contains("no Heavy style") && w[0].contains("Bold"),
        "{w:?}"
    );
    let ok = Bar {
        font_style: "Bold".into(),
        ..bar
    };
    assert!(font_warnings(&ok).is_empty());
}

#[test]
fn workspaces_follow_their_display() {
    let (_h, paths) = home(None);
    let text = render(&paths, &Bar::default()).unwrap().remove(0).text;
    assert!(text.contains("ALL_DISPLAYS=0"), "{text}");
    assert!(text.contains("front_app_switched display_change"), "{text}");
}

#[test]
fn pills_can_sit_in_the_centre() {
    let (_h, paths) = home(None);
    let mut bar = Bar::default();
    // The habits pill and the theme pill move to the centre, habits first.
    for p in bar.pills.iter_mut() {
        if p.items
            .iter()
            .any(|i| i.kind == "habits" || i.kind == "palette")
        {
            p.side = "center".into();
        }
    }
    let at = |bar: &Bar, kind: &str| {
        bar.pills
            .iter()
            .position(|p| p.items.iter().any(|i| i.kind == kind))
            .unwrap()
    };
    let palette = bar.pills.remove(at(&bar, "palette"));
    bar.pills.insert(at(&bar, "habits") + 1, palette);
    bar.validate().unwrap();
    let rc = render(&paths, &bar).unwrap().remove(0).text;
    assert!(rc.contains("--add item habits center"), "{rc}");
    assert!(rc.contains("pill pill.center.0 habits"), "{rc}");
    assert!(rc.contains("--set palette position=center"), "{rc}");
    assert!(rc.contains("--move palette after palette_gap"), "{rc}");
    bar.pills[0].side = "middle".into();
    assert!(bar.validate().is_err());
}

#[test]
fn pills_move_as_a_whole() {
    // Default, on screen: 1 workspaces, 2 stats | 3 palette, 4 habits, 5 weather…
    let sides = |bar: &Bar| {
        bar.screen_order()
            .iter()
            .map(|&i| format!("{}:{}", &bar.pills[i].side[..1], bar.pills[i].items[0].kind))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut bar = Bar::default();
    assert_eq!(
        sides(&bar),
        "l:workspaces l:cpu r:palette r:habits r:weather"
    );
    assert_eq!(bar.find_pill("2").unwrap(), bar.find_pill("cpu").unwrap());
    assert!(bar.find_pill("9").is_err() && bar.find_pill("nope").is_err());

    // Workspaces before the stats: one step right swaps them.
    let i = bar.find_pill("workspaces").unwrap();
    bar.move_pill(i, Place::Step(1)).unwrap();
    assert_eq!(
        sides(&bar),
        "l:cpu l:workspaces r:palette r:habits r:weather"
    );
    // At the end of the left, the next step goes into the (empty) centre.
    let i = bar.find_pill("workspaces").unwrap();
    bar.move_pill(i, "next".parse().unwrap()).unwrap();
    assert_eq!(
        sides(&bar),
        "l:cpu c:workspaces r:palette r:habits r:weather"
    );
    // Habits to the centre's end, then the theme pill before it.
    let i = bar.find_pill("habits").unwrap();
    bar.move_pill(i, "centre".parse().unwrap()).unwrap();
    let (p, h) = (
        bar.find_pill("palette").unwrap(),
        bar.find_pill("habits").unwrap(),
    );
    bar.move_pill(p, Place::Before(h)).unwrap();
    assert_eq!(
        sides(&bar),
        "l:cpu c:workspaces c:palette c:habits r:weather"
    );
    // Stepping left from the centre's first goes to the left's end.
    let i = bar.find_pill("workspaces").unwrap();
    bar.move_pill(i, Place::Step(-1)).unwrap();
    assert_eq!(
        sides(&bar),
        "l:cpu l:workspaces c:palette c:habits r:weather"
    );
    // The screen's edges don't move anything.
    let i = bar.find_pill("cpu").unwrap();
    assert_eq!(bar.move_pill(i, Place::Step(-1)).unwrap(), i);
    // The file stays in screen order, so it reads left to right.
    assert_eq!(bar.screen_order(), (0..bar.pills.len()).collect::<Vec<_>>());
    bar.validate().unwrap();
    assert!("middle".parse::<Place>().is_err());
}

#[test]
fn the_dispatch_pill_listens_for_dispatch() {
    let (_h, paths) = home(None);
    let mut bar = Bar::default();
    bar.pills.push(Pill {
        side: "right".into(),
        items: vec![Item::of(KindId::Dispatch)],
        ..Pill::default()
    });
    bar.validate().unwrap();
    let files = render(&paths, &bar).unwrap();
    let rc = &files[0].text;
    assert!(rc.contains("--add event dispatch_update"), "{rc}");
    assert!(
        rc.contains("--subscribe dispatch dispatch_update system_woke"),
        "{rc}"
    );
    assert!(rc.contains("dispatch://open/research"), "{rc}");
    assert!(files.iter().any(|f| f.path.ends_with("bar/dispatch.sh")));
}

/// The stats item passes the interval and the GPU reading to stats.sh, the feeder
/// ships with the scripts, the GPU temperature pill exists, and `gpu` only takes busy or raw.
#[test]
fn stats_pass_the_interval_and_gpu_reading() {
    let (_h, paths) = home(None);
    let mut bar = Bar {
        stats_every: 3,
        ..Bar::default()
    };
    let stats = bar
        .pills
        .iter_mut()
        .find(|p| p.items.iter().any(|i| i.kind == "gpu"))
        .unwrap();
    stats.items.push(Item::of(KindId::Gputemp));
    stats
        .items
        .iter_mut()
        .find(|i| i.kind == "gpu")
        .unwrap()
        .gpu = "raw".into();
    bar.validate().unwrap();
    let files = render(&paths, &bar).unwrap();
    let rc = &files[0].text;
    assert!(rc.contains("EVERY=3 GPU=raw"), "{rc}");
    assert!(rc.contains("--add item gputemp left"), "{rc}");
    assert!(
        rc.contains("STATS=\"cpu gpu temp pwr mem disk vpn net gputemp\""),
        "{rc}"
    );
    assert!(files.iter().any(|f| f.path.ends_with("bar/stats_feed.sh")));
    stats_gpu(&mut bar, "fast");
    assert!(bar.validate().is_err());
}

fn stats_gpu(bar: &mut Bar, mode: &str) {
    for p in &mut bar.pills {
        for i in &mut p.items {
            if i.kind == "gpu" {
                i.gpu = mode.into();
            }
        }
    }
}

/// A fake `macmon` (two samples) and `sketchybar` (writes its arguments down) on PATH.
fn fake_tools(dir: &std::path::Path, sketchybar_fails: bool) -> std::path::PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let sample = r#"{"all_power":3.0,"cpu_active_ratio":0.25,"gpu_active_ratio":0.9,"ram_total":1000,"ram_usage":500,"sys_power":20.5,"temp":{"cpu_temp_avg":72.4,"gpu_temp_avg":40.0}}"#;
    let exe = |name: &str, body: String| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&p)
            .status()
            .unwrap();
    };
    exe("macmon", format!("echo '{sample}'; echo '{sample}'"));
    let log = dir.join("calls");
    exe(
        "sketchybar",
        format!(
            "echo \"$*\" >> '{}'{}",
            log.display(),
            if sketchybar_fails { "; exit 1" } else { "" }
        ),
    );
    bin
}

fn run_feeder(dir: &std::path::Path, bin: &std::path::Path) -> std::process::Output {
    let feed = dir.join("stats_feed.sh");
    fs::write(
        &feed,
        SCRIPTS
            .iter()
            .find(|(n, _)| *n == "stats_feed.sh")
            .unwrap()
            .1,
    )
    .unwrap();
    let colours = dir.join(".config/palette/current");
    fs::create_dir_all(&colours).unwrap();
    fs::write(
        colours.join("sketchybar.sh"),
        "RED=0xffff0000 YELLOW=0xffffff00 GREY=0xff777777 C_blue=0xff0000ff\n",
    )
    .unwrap();
    std::process::Command::new("bash")
        .arg(&feed)
        .env("HOME", dir)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("FEED", "cpu gpu temp gputemp pwr mem")
        .env("EVERY", "1")
        .env("GPU", "busy")
        .env("ICON_KEY", "blue")
        .output()
        .unwrap()
}

#[test]
fn the_feeder_sets_every_item_from_one_macmon() {
    let h = tempfile::tempdir().unwrap();
    let bin = fake_tools(h.path(), false);
    let out = run_feeder(h.path(), &bin);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let calls = fs::read_to_string(h.path().join("calls")).unwrap();
    let first = calls.lines().next().unwrap();
    assert_eq!(calls.lines().count(), 2, "one batch per sample: {calls}");
    // Labels, and colours by level from the theme file read at each sample.
    assert!(
        first.contains("--set cpu label=25% icon.color=0xff0000ff"),
        "{first}"
    );
    assert!(
        first.contains("--set gpu label=90% icon.color=0xffff0000"),
        "{first}"
    );
    assert!(
        first.contains("--set mem label=50% icon.color=0xff0000ff"),
        "{first}"
    );
    assert!(
        first.contains("--set temp label=72\u{b0} icon.color=0xffffff00"),
        "{first}"
    );
    assert!(
        first.contains("--set gputemp label=40\u{b0} icon.color=0xff0000ff"),
        "{first}"
    );
    assert!(
        first.contains("--set pwr label=20W icon.color=0xffffff00"),
        "{first}"
    );
}

#[test]
fn the_feeder_stops_when_the_bar_is_gone() {
    let h = tempfile::tempdir().unwrap();
    let bin = fake_tools(h.path(), true);
    let out = run_feeder(h.path(), &bin);
    assert!(!out.status.success());
    let calls = fs::read_to_string(h.path().join("calls")).unwrap();
    assert_eq!(
        calls.lines().count(),
        1,
        "stopped after the first failed --set: {calls}"
    );
}

/// `palette desktop bar set gpu=raw` sets every GPU pill; a key for a pill the bar lacks fails.
#[test]
fn set_reaches_the_items_options() {
    let (_h, paths) = home(None);
    let mut bar = Bar::default();
    bar.pills
        .retain(|p| !p.items.iter().any(|i| i.kind == "habits"));
    super::super::set(&paths, Tool::Bar, toml::Value::try_from(&bar).unwrap()).unwrap();
    let pair = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
    super::super::set_keys(&paths, Tool::Bar, &pair("gpu", "raw")).unwrap();
    let saved: Bar = super::super::get(&paths, Tool::Bar)
        .unwrap()
        .try_into()
        .unwrap();
    let gpu = saved
        .pills
        .iter()
        .flat_map(|p| &p.items)
        .find(|i| i.kind == "gpu")
        .unwrap();
    assert_eq!(gpu.gpu, "raw");
    assert!(super::super::set_keys(&paths, Tool::Bar, &pair("gpu", "fast")).is_err());
}

/// stats.sh with macmon: starts the feeder once (the second run keeps it), never runs `top`,
/// and still sets the network itself.
#[test]
fn stats_start_the_feeder_once_and_skip_top() {
    let h = tempfile::tempdir().unwrap();
    let dir = h.path();
    let bin = fake_tools(dir, false);
    let exe = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&p)
            .status()
            .unwrap();
    };
    exe("macmon", "sleep 20");
    exe(
        "top",
        &format!("echo top >> '{}'", dir.join("top").display()),
    );
    for (name, text) in SCRIPTS {
        fs::write(dir.join(name), text).unwrap();
    }
    let run = || {
        std::process::Command::new("bash")
            .arg(dir.join("stats.sh"))
            .env("HOME", dir)
            .env("TMPDIR", dir)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin.display()),
            )
            .env("STATS", "cpu gpu mem net")
            .env("EVERY", "3")
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    let pidfile = fs::read_to_string(dir.join("palette_stats_feed")).unwrap();
    let pid = pidfile.lines().next().unwrap().to_string();
    assert_eq!(pidfile.lines().nth(1), Some("cpu gpu mem|3|busy|blue"));
    assert!(run().status.success());
    let again = fs::read_to_string(dir.join("palette_stats_feed")).unwrap();
    assert_eq!(
        again.lines().next(),
        Some(pid.as_str()),
        "the feeder was kept"
    );
    assert!(!dir.join("top").exists(), "top ran");
    let calls = fs::read_to_string(dir.join("calls")).unwrap();
    assert!(calls.contains("--set net"), "{calls}");
    assert!(
        !calls.contains("--set cpu"),
        "the feeder sets the CPU: {calls}"
    );
    // The feeder's whole group goes (bash, macmon, awk).
    std::process::Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .status()
        .unwrap();
}

/// Performance mode slows stats 10×, every other timed pill 3× (at most an hour), never
/// the clock; the saved bar stays as it was.
#[test]
fn performance_mode_slows_by_fixed_multiples() {
    let (_h, paths) = home(None);
    let bar = Bar::default();
    let freq = |rc: &str, item: &str| -> u32 {
        let line = rc
            .lines()
            .find(|l| l.contains(&format!("--add item {item} ")))
            .unwrap_or_else(|| panic!("{item}"));
        let at = line.find("update_freq=").unwrap() + "update_freq=".len();
        line[at..]
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let before = render(&paths, &bar).unwrap().remove(0).text;
    crate::performance(&paths, Some(true), &[]).unwrap();
    let after = render(&paths, &bar).unwrap().remove(0).text;
    assert_eq!(
        freq(&before, "stats_dispatcher") * 10,
        freq(&after, "stats_dispatcher")
    );
    assert_eq!(
        freq(&before, "space_dispatcher") * 3,
        freq(&after, "space_dispatcher")
    );
    assert_eq!(freq(&before, "battery") * 3, freq(&after, "battery"));
    assert_eq!(freq(&after, "weather"), 2700);
    assert_eq!(freq(&before, "clock"), freq(&after, "clock"));
    assert!(after.contains("EVERY=50"), "the feeder slows too");
    assert_eq!(bar, Bar::default());
}

/// Time left looks every 2 minutes, and every 10 in Performance mode (the other pills keep 3×);
/// a refresh you set yourself is yours, slowed like any other.
#[test]
fn time_left_looks_every_two_minutes_and_ten_in_performance_mode() {
    let (_h, paths) = home(None);
    let mut bar = Bar {
        pills: vec![Pill::of("right", &[KindId::BatteryTime, KindId::Battery])],
        ..Bar::default()
    };
    let freq = |bar: &Bar, item: &str| -> u32 {
        let rc = render(&paths, bar).unwrap().remove(0).text;
        let line = rc
            .lines()
            .find(|l| l.contains(&format!("--add item {item} ")))
            .unwrap_or_else(|| panic!("{item}"));
        let at = line.find("update_freq=").unwrap() + "update_freq=".len();
        line[at..]
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(freq(&bar, "battery_time"), 120);
    assert_eq!(freq(&bar, "battery"), 120);
    crate::performance(&paths, Some(true), &[]).unwrap();
    assert_eq!(freq(&bar, "battery_time"), 600);
    assert_eq!(freq(&bar, "battery"), 360);
    bar.pills[0].items[0].every = 100;
    assert_eq!(freq(&bar, "battery_time"), 300);
    crate::performance(&paths, Some(false), &[]).unwrap();
    assert_eq!(freq(&bar, "battery_time"), 100);
}

/// Time left, for each state `pmset` prints: hours while on battery or charging, else hidden.
#[test]
fn time_left_reads_every_state_of_the_battery() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub("pmset", "printf '%s\\n' \"$BATT_OUT\"");
    stub("sketchybar", "echo \"$*\"");
    let script = h.path().join("widgets.sh");
    let text = SCRIPTS.iter().find(|(n, _)| *n == "widgets.sh").unwrap().1;
    fs::write(&script, text).unwrap();
    let run = |state: &str| {
        let out = std::process::Command::new("bash")
            .args([script.to_str().unwrap(), "battery_time"])
            .env_clear()
            .env("HOME", h.path())
            .env("NAME", "battery_time")
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .envs([("BLUE", "B"), ("GREY", "X"), ("RED", "R")])
            .envs([("YELLOW", "Y"), ("GREEN", "G"), ("ICON_KEY", "none")])
            .env(
                "BATT_OUT",
                format!(
                    "Now drawing from 'x'\n -InternalBattery-0 (id=1)\t63%; {state} present: true"
                ),
            )
            .output()
            .unwrap();
        assert!(
            out.stderr.is_empty(),
            "{state}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let shown = |icon: &str, colour: &str, label: &str| {
        format!("--set battery_time drawing=on icon={icon} icon.color={colour} label={label}")
    };
    let (glass, watch) = ("\u{f252}", "\u{f2f2}");
    for (state, want) in [
        ("discharging; 5:05 remaining", shown(glass, "B", "5.1h")),
        ("discharging; 12:00 remaining", shown(glass, "B", "12.0h")),
        ("discharging; 1:00 remaining", shown(glass, "B", "1.0h")),
        ("discharging; 0:59 remaining", shown(glass, "Y", "1.0h")),
        ("discharging; 0:20 remaining", shown(glass, "Y", "0.3h")),
        ("discharging; 0:09 remaining", shown(glass, "R", "0.2h")),
        ("discharging; (no estimate)", shown(glass, "X", "--")),
        ("charging; 0:48 remaining", shown(watch, "G", "0.8h")),
        ("charging; (no estimate)", shown(watch, "G", "--")),
        ("charging; 0:00 remaining", shown(watch, "G", "--")),
        (
            "finishing charge; 0:08 remaining",
            shown(watch, "G", "0.1h"),
        ),
    ] {
        assert_eq!(run(state), want, "{state}");
    }
    for state in ["charged; 0:00 remaining", "AC attached; not charging"] {
        assert_eq!(run(state), "--set battery_time drawing=off", "{state}");
    }
}

/// Just plugged in, macOS says "not charging" until its next look: Time left stays and looks again,
/// and hides only when that's still so.
#[test]
fn time_left_waits_for_the_charge_to_start() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let (state, shown) = (h.path().join("state"), h.path().join("shown"));
    let looks = h.path().join("looks"); // one line per look a plug change starts in the background
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub("pmset", &format!("cat '{}'", state.display()));
    stub(
        "sketchybar",
        &format!(
            "echo \"$*\" >> '{}'; [ \"$SENDER\" = again ] && echo >> '{}'; exit 0",
            shown.display(),
            looks.display()
        ),
    );
    let script = h.path().join("widgets.sh");
    let text = SCRIPTS.iter().find(|(n, _)| *n == "widgets.sh").unwrap().1;
    fs::write(&script, text).unwrap();
    let battery = |now: &str| fs::write(&state, format!(" -Internal\t81%; {now}")).unwrap();
    let run = |sender: &str| {
        let _ = fs::remove_file(&shown);
        let ok = std::process::Command::new("bash")
            .args([script.to_str().unwrap(), "battery_time"])
            .env_clear()
            .env("HOME", h.path())
            .env("NAME", "battery_time")
            .env("SENDER", sender)
            .env("LOOK_AGAIN", "0.3")
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .envs([("GREEN", "G"), ("ICON_KEY", "none")])
            .status()
            .unwrap();
        assert!(ok.success());
    };
    let said = || fs::read_to_string(&shown).unwrap_or_default();
    let wait_for = |what: &str| {
        let t = std::time::Instant::now();
        while !said().contains(what) {
            assert!(t.elapsed().as_secs() < 10, "{what}: {}", said());
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    // Each plug change looks again twice (LOOK_AGAIN has one wait, then the last look).
    let looks_done = |n: usize| {
        let t = std::time::Instant::now();
        while fs::read_to_string(&looks)
            .unwrap_or_default()
            .lines()
            .count()
            < n
        {
            assert!(t.elapsed().as_secs() < 10, "{n} looks: {}", said());
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    battery("AC attached; not charging present: true");
    run("power_source_change");
    assert!(
        said().contains("drawing=on") && said().contains("label=--"),
        "{}",
        said()
    );
    // Then it charges.
    battery("charging; 0:48 remaining present: true");
    wait_for("label=0.8h");
    looks_done(2);
    // It never does (a charge limit): hidden by the last look.
    battery("AC attached; not charging present: true");
    run("power_source_change");
    wait_for("drawing=off");
    looks_done(4);
    // No plug change: hidden at once, as before.
    run("routine");
    assert_eq!(said().trim(), "--set battery_time drawing=off");
}

/// The Battery pill in Low Power Mode: yellow for the level icon and the bolt, red still wins below
/// 13 % on battery; no `pmset -g` (or no such line) is today's look.
#[test]
fn the_battery_pill_shows_low_power_mode() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub(
        "pmset",
        "if [ \"$*\" = '-g batt' ]; then printf '%s\\n' \"$BATT_OUT\"; exit 0; fi\n\
         [ \"$LPM\" = fail ] && exit 1\n\
         printf 'System-wide power settings:\\n sleep 1\\n'\n\
         [ -n \"$LPM\" ] && printf ' lowpowermode         %s\\n' \"$LPM\"\n\
         echo ' womp 0'",
    );
    stub("sketchybar", "echo \"$*\"");
    let script = h.path().join("widgets.sh");
    let text = SCRIPTS.iter().find(|(n, _)| *n == "widgets.sh").unwrap().1;
    fs::write(&script, text).unwrap();
    let run = |pct: u8, source: &str, lpm: &str| {
        let out = std::process::Command::new("bash")
            .args([script.to_str().unwrap(), "battery"])
            .env_clear()
            .env("HOME", h.path())
            .env("NAME", "battery")
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .envs([("BLUE", "B"), ("RED", "R"), ("YELLOW", "Y"), ("GREEN", "G")])
            .env("ICON_KEY", "none")
            .env("LPM", lpm)
            .env(
                "BATT_OUT",
                format!("Now drawing from '{source}'\n -InternalBattery-0\t{pct}%; x"),
            )
            .output()
            .unwrap();
        assert!(
            out.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let (full, half, quarter, empty, bolt) =
        ("\u{f240}", "\u{f242}", "\u{f243}", "\u{f244}", "\u{f0e7}");
    // Level, icon on battery, colour on battery without and with Low Power Mode.
    for (pct, icon, normal, low) in [
        (100, full, "B", "Y"),
        (50, half, "B", "Y"),
        (13, quarter, "B", "Y"),
        (5, empty, "R", "R"),
    ] {
        // `fail`: pmset -g errors; "": it prints no such line.
        for (lpm, on) in [("0", false), ("1", true), ("fail", false), ("", false)] {
            for (source, icon, colour) in [
                ("Battery Power", icon, if on { low } else { normal }),
                ("AC Power", bolt, if on { "Y" } else { "G" }),
            ] {
                assert_eq!(
                    run(pct, source, lpm),
                    format!("--set battery icon={icon} icon.color={colour} label={pct}"),
                    "{pct} % on {source}, lowpowermode {lpm:?}"
                );
            }
        }
    }
}

/// The volume pill's icon follows the output (fixtures: `tests/fixtures/audio`), muted still looks
/// muted, and a volume step draws the last output read: it never waits for `system_profiler`.
#[test]
fn the_volume_icon_follows_the_output() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub("osascript", "echo \"$VOL_OUT\"");
    stub("sketchybar", "echo \"$*\" >> \"$HOME/shown\"");
    stub(
        "system_profiler",
        "echo \"$*\" >> \"$HOME/reads\"; cat \"$HOME/audio.json\"",
    );
    let script = h.path().join("widgets.sh");
    let text = SCRIPTS.iter().find(|(n, _)| *n == "widgets.sh").unwrap().1;
    fs::write(&script, text).unwrap();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/audio");
    let case = |name: &str| {
        let home = h.path().join(name);
        fs::create_dir_all(&home).unwrap();
        home
    };
    let plug = |home: &std::path::Path, fixture: &str| {
        fs::copy(
            fixtures.join(format!("{fixture}.json")),
            home.join("audio.json"),
        )
        .unwrap();
    };
    // A step in a process group of its own; the group is gone once its reader is done.
    let start = |home: &std::path::Path, volume: &str, path: &str, wait: &str| -> u32 {
        let mut child = std::process::Command::new("bash")
            .args([script.to_str().unwrap(), "volume"])
            .env_clear()
            .env("HOME", home)
            .env("NAME", "volume")
            .env("SENDER", "volume_change")
            .env("OUTPUT_WAIT", wait)
            .env("PATH", format!("{path}{}:/usr/bin:/bin", bin.display()))
            .envs([("BLUE", "B"), ("GREY", "X"), ("ICON_KEY", "none")])
            .env("VOL_OUT", volume)
            .process_group(0)
            .spawn()
            .unwrap();
        assert!(child.wait().unwrap().success());
        child.id()
    };
    let settle = |group: u32| {
        let t = std::time::Instant::now();
        while std::process::Command::new("/bin/kill")
            .args(["-0", "--", &format!("-{group}")])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
        {
            assert!(t.elapsed().as_secs() < 10, "the reader is stuck");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let step = |home: &std::path::Path, volume: &str, path: &str| {
        settle(start(home, volume, path, "0.05"));
    };
    let lines = |home: &std::path::Path, file: &str| -> Vec<String> {
        let text = fs::read_to_string(home.join(file)).unwrap_or_default();
        text.lines().map(String::from).collect()
    };
    let shown = |icon: &str, colour: &str, label: &str| {
        format!("--set volume icon={icon} icon.color={colour} label={label}")
    };
    let (up, down, off) = ("\u{f028}", "\u{f027}", "\u{f026}");
    let (phones, speaker, screen) = ("\u{f025}", "\u{f04c3}", "\u{f26c}");

    for (fixture, icon) in [
        ("builtin", up),
        ("bluetooth-headset", phones),
        ("bluetooth-speaker", speaker),
        ("bluetooth-unlisted", phones),
        ("bluetooth-same-name", phones),
        ("wired-headphones", phones),
        ("usb-speakers", speaker),
        ("usb-interface", up),
        ("hdmi", screen),
        ("displayport", screen),
        ("airplay", screen),
        ("virtual", up),
    ] {
        let home = case(fixture);
        plug(&home, fixture);
        step(&home, "50 false", "");
        // The next step knows the output at once.
        step(&home, "50 false", "");
        assert_eq!(
            lines(&home, "shown").last().unwrap(),
            &shown(icon, "B", "50"),
            "{fixture}"
        );
    }

    // Muted, silent and unreadable look as before, whatever the output; low volume keeps the
    // output's icon.
    let home = case("states");
    plug(&home, "bluetooth-headset");
    step(&home, "50 false", "");
    for (volume, want) in [
        ("50 true", shown(off, "X", "50")),
        ("0 false", shown(off, "X", "0")),
        ("missing value missing value", shown(off, "X", "0")),
        ("10 false", shown(phones, "B", "10")),
    ] {
        step(&home, volume, "");
        assert_eq!(lines(&home, "shown").last().unwrap(), &want, "{volume}");
    }

    // A switch: the step draws the old icon, then the reader redraws with the new one.
    plug(&home, "builtin");
    step(&home, "10 false", "");
    let said = lines(&home, "shown");
    assert_eq!(
        said[said.len() - 2..],
        [shown(phones, "B", "10"), shown(down, "B", "10")]
    );

    // Many steps, few reads; and a lock left by a reader that died doesn't stop the next.
    let reads = lines(&home, "reads").len();
    let burst: Vec<u32> = (0..10).map(|_| start(&home, "50 false", "", "1")).collect();
    burst.into_iter().for_each(settle);
    let new = lines(&home, "reads").len() - reads;
    assert!((1..=4).contains(&new), "{new} reads for 10 steps");
    let lock = home.join("Library/Caches/palette/output.lock");
    fs::create_dir(&lock).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(300);
    fs::File::open(&lock).unwrap().set_modified(old).unwrap();
    plug(&home, "hdmi");
    step(&home, "50 false", "");
    assert_eq!(
        lines(&home, "shown").last().unwrap(),
        &shown(screen, "B", "50")
    );

    // No `jq`, or `system_profiler` failing: today's icon, even after a headset.
    let broken = h.path().join("broken");
    fs::create_dir_all(&broken).unwrap();
    for tool in ["jq", "system_profiler"] {
        let home = case(&format!("no-{tool}"));
        plug(&home, "bluetooth-headset");
        step(&home, "50 false", "");
        let p = broken.join(tool);
        fs::write(&p, "#!/bin/bash\nexit 127\n").unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path = format!("{}:", broken.display());
        step(&home, "50 false", &path);
        assert_eq!(
            lines(&home, "shown").last().unwrap(),
            &shown(up, "B", "50"),
            "{tool}"
        );
        fs::remove_file(p).unwrap();
    }
}

/// An app switch sends two events at once; the workspaces are drawn once, by the last.
#[test]
fn one_app_switch_draws_the_workspaces_once() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let calls = h.path().join("calls");
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub(
        "aerospace",
        &format!(
            "echo \"$SENDER_TAG $*\" >> '{}'\ncase \"$*\" in *monitor*) echo '1|1';; *focused*) echo 1;; esac",
            calls.display()
        ),
    );
    stub("sketchybar", ":");
    let script = h.path().join("spaces.sh");
    fs::write(
        &script,
        SCRIPTS.iter().find(|(n, _)| *n == "spaces.sh").unwrap().1,
    )
    .unwrap();
    let run = |sender: &str| {
        std::process::Command::new("bash")
            .arg(&script)
            .env("HOME", h.path())
            .env("TMPDIR", h.path())
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("SENDER", sender)
            .env("SENDER_TAG", sender)
            .env("SLOTS", "12")
            .spawn()
            .unwrap()
    };
    let (mut a, mut b) = (run("front_app_switched"), run("aerospace_workspace_change"));
    a.wait().unwrap();
    b.wait().unwrap();
    let log = fs::read_to_string(&calls).unwrap();
    let windows = log.lines().filter(|l| l.contains("list-windows")).count();
    assert_eq!(windows, 1, "one run draws the bar: {log}");
    // A timer run (routine) never waits.
    let mut c = run("routine");
    c.wait().unwrap();
    let log = fs::read_to_string(&calls).unwrap();
    assert_eq!(
        log.lines().filter(|l| l.contains("list-windows")).count(),
        2,
        "{log}"
    );
}

/// A workspace whose windows are all off screen gets a faded
/// label; one with any window on screen stays as it was; no on-screen answer fades nothing.
#[test]
fn workspaces_with_only_off_screen_windows_fade() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let drawn = h.path().join("drawn");
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub(
        "aerospace",
        "case \"$*\" in\n\
         *list-windows*) printf '1|Zed|11\\n2|Ollama|22\\n3|Zed|33\\n3|Ollama|44\\n';;\n\
         *monitor*) printf '1|1\\n2|1\\n3|1\\n';;\n\
         *focused*) echo 9;;\nesac",
    );
    stub(
        "sketchybar",
        &format!("printf '%s\\n' \"$@\" > '{}'", drawn.display()),
    );
    let script = h.path().join("spaces.sh");
    fs::write(
        &script,
        SCRIPTS.iter().find(|(n, _)| *n == "spaces.sh").unwrap().1,
    )
    .unwrap();
    let draw_in = |text: Option<&str>, onscreen: &str| {
        let ok = std::process::Command::new("bash")
            .arg(&script)
            .env("HOME", h.path())
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("FG", "0xffeeeeee")
            .envs(text.map(|c| ("C_red", c)))
            .env("TEXT_KEY", "red")
            .env("PALETTE_ONSCREEN", onscreen)
            .status()
            .unwrap();
        assert!(ok.success());
        let out = fs::read_to_string(&drawn).unwrap();
        // The label colour each slot got, in order.
        out.lines()
            .filter_map(|l| l.strip_prefix("label.color="))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let draw = |onscreen: &str| draw_in(None, onscreen);
    // The bar's text colour, faded too.
    assert_eq!(
        draw_in(Some("0xffef5d67"), "11 33"),
        ["0xffef5d67", "0x66ef5d67", "0xffef5d67"]
    );
    // Ollama's window 22 is off screen: workspace 2 fades; 3 has Zed on screen.
    assert_eq!(draw("11 33"), ["0xffeeeeee", "0x66eeeeee", "0xffeeeeee"]);
    // No answer (Linux, an older macOS): nothing fades.
    assert_eq!(draw(""), ["0xffeeeeee"; 3]);
}

/// Apps the icon font lacks get one from
/// Palette's small map; your icon_map.sh wins wherever it knows the app.
#[test]
fn apps_the_icon_font_lacks_get_the_nearest_glyph() {
    let h = tempfile::tempdir().unwrap();
    let map = h.path().join(".config/sketchybar/helpers/icon_map.sh");
    fs::create_dir_all(map.parent().unwrap()).unwrap();
    fs::write(
        &map,
        "__icon_map() { case \"$1\" in Ghostty) icon_result=\":ghostty:\";; Herdr) icon_result=\":mine:\";; *) icon_result=\":default:\";; esac; }\n",
    )
    .unwrap();
    for script in ["spaces.sh", "front_app.sh"] {
        let text = SCRIPTS.iter().find(|(n, _)| *n == script).unwrap().1;
        // Each script calls the fallback only after your map says :default:.
        assert!(
            text.contains("[ \"$icon_result\" = \":default:\" ] && palette_icon"),
            "{script}"
        );
        // Palette's fallback function as the script has it, after your map.
        let start = text.find("palette_icon() {").unwrap();
        let end = start + text[start..].find("\n}\n").unwrap() + 3;
        let probe = format!(
            "source \"$HOME/.config/sketchybar/helpers/icon_map.sh\"\n{}\n\
             for a in 'Rex Beta' Rex Herdr Ghostty Sonos Orca 'DeepSeek Harness'; do __icon_map \"$a\"; \
             [ \"$icon_result\" = :default: ] && palette_icon \"$a\"; echo \"$icon_result\"; done",
            &text[start..end]
        );
        let out = std::process::Command::new("bash")
            .args(["-c", &probe])
            .env("HOME", h.path())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            ":terminal:\n:terminal:\n:mine:\n:ghostty:\n:default:\n:code:\n:deepseek:\n",
            "{script}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn your_apps_keeps_the_ones_on_this_mac_and_layouts_follow_the_theme_pill() {
    let mut bar = Bar::default();
    bar.pills
        .retain(|p| !p.items.iter().any(|i| i.kind == "habits"));
    let added = presets::add(&mut bar, "apps", "right", &|k| k == "habits").unwrap();
    let p = &bar.pills[added.pill.unwrap()];
    assert_eq!(
        p.items.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(),
        ["habits"]
    );
    assert_eq!(added.skipped, ["Dispatch (not on this Mac)"]);
    bar.validate().unwrap();
    // Every layout brings Palette's theme pill; Default leaves the Habit Tracker to Your apps.
    bar.pills
        .retain(|p| !p.items.iter().any(|i| i.kind == "palette"));
    presets::add(&mut bar, "default", "right", &|_| true).unwrap();
    let kinds: Vec<&str> = bar
        .pills
        .iter()
        .flat_map(|p| &p.items)
        .map(|i| i.kind.as_str())
        .collect();
    assert!(
        kinds.contains(&"palette") && !kinds.contains(&"habits"),
        "{kinds:?}"
    );
    bar.validate().unwrap();
    for l in presets::LOOKS {
        presets::with_look(&bar, l.id, Some(37))
            .unwrap()
            .validate()
            .unwrap();
    }
}

/// The now-playing item, its beat lines left of the title on screen (right side: added
/// right to left), the click and the title's width/scroll, and no beat lines in "Slower bar".
#[test]
fn now_playing_renders_title_and_beat_lines() {
    let (_h, paths) = home(None);
    let mut bar = Bar::default();
    let mut np = Item::of(KindId::Nowplaying);
    np.width = 30;
    np.scroll = false;
    np.action = "open".into();
    bar.pills.push(Pill {
        side: "right".into(),
        items: vec![np],
        ..Pill::default()
    });
    bar.validate().unwrap();
    let rc = &render(&paths, &bar).unwrap()[0].text;
    // 30 characters of 12 pt text, 0.6 of the size each: the same for any title, and nothing
    // of SketchyBar's own scrolling (it leaves part of the pill empty).
    assert!(rc.contains("label.width=216 "), "{rc}");
    assert!(
        !rc.contains("scroll_texts") && !rc.contains("max_chars"),
        "{rc}"
    );
    assert!(rc.contains("WIDTH=30 SCROLL=0 BEATS=5 BOX=216 FONT=\"JetBrainsMono Nerd Font\" STYLE=\"Bold\" SIZE=12 bash"), "{rc}");
    assert!(rc.contains("nowplaying.sh\" open'"), "{rc}");
    let at = |s: &str| rc.find(s).unwrap_or_else(|| panic!("{s} missing"));
    assert!(at("--add item nowplaying.title right") < at("--add item nowplaying right"));
    assert!(at("--add item nowplaying right") < at("--add item beat.5 right"));
    assert!(at("--add item beat.5 right") < at("--add item beat.1 right"));
    assert!(
        rc.contains(
            "pill pill.right.0 nowplaying.title nowplaying beat.5 beat.4 beat.3 beat.2 beat.1"
        ),
        "{rc}"
    );
    assert!(wants_beats(&paths, &bar));
    // Slower bar: no beat lines, the title stays.
    crate::settings::update(&paths, |s| {
        s.performance.on = true;
        Ok(())
    })
    .unwrap();
    let rc = &render(&paths, &bar).unwrap()[0].text;
    assert!(
        rc.contains("--add item nowplaying") && !rc.contains("beat.1"),
        "{rc}"
    );
    assert!(rc.contains("BEATS=0"));
    assert!(!wants_beats(&paths, &bar));
    // Icon only: no title, and the icon's own space at the pill's end.
    bar.pills.last_mut().unwrap().items[0].width = 0;
    bar.validate().unwrap();
    let rc = &render(&paths, &bar).unwrap()[0].text;
    assert!(
        rc.contains("label.drawing=off") && rc.contains("WIDTH=0 SCROLL=0"),
        "{rc}"
    );
    let line = rc.lines().find(|l| l.contains("WIDTH=0")).unwrap();
    assert!(line.contains("icon.padding_right=12"), "{line}");
    assert!(!rc.contains("nowplaying.title"), "{rc}");
    // Checked: width and click.
    bar.pills.last_mut().unwrap().items[0].width = 3;
    assert!(bar.validate().unwrap_err().to_string().contains("6 to 80"));
}

/// The item's script keeps one feeder and replaces it when the settings change.
#[test]
fn now_playing_keeps_one_feeder() {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let sb = bin.join("sketchybar");
    fs::write(&sb, "#!/bin/bash\n:\n").unwrap();
    fs::set_permissions(&sb, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let dir = h.path().join("bar");
    fs::create_dir_all(&dir).unwrap();
    for name in ["nowplaying.sh", "nowplaying.js"] {
        fs::write(
            dir.join(name),
            SCRIPTS.iter().find(|(n, _)| *n == name).unwrap().1,
        )
        .unwrap();
    }
    let run_as = |sender: &str, width: &str| {
        std::process::Command::new("bash")
            .arg(dir.join("nowplaying.sh"))
            .env("SENDER", sender)
            .env("HOME", h.path())
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("WIDTH", width)
            .status()
            .unwrap();
        fs::read_to_string(h.path().join("Library/Caches/palette/nowplaying.pid")).unwrap()
    };
    let run = |width: &str| run_as("routine", width);
    let first = run("24");
    assert_eq!(run("24"), first, "still running: not started again");
    let second = run("30");
    assert_ne!(second, first, "new settings: a new feeder");
    // The bar was reloaded, so its items are hidden: a new feeder shows them at once.
    let third = run_as("forced", "30");
    assert_ne!(third, second, "a reload: a new feeder");
    let pid = third.lines().next().unwrap().to_string();
    let _ = std::process::Command::new("kill")
        .args(["-TERM", &format!("-{pid}")])
        .status();
}

#[test]
fn scripts_follow_the_apps_version_only_for_a_managed_bar() {
    let (_h, paths) = home(None);
    let dir = scripts_dir(&paths);
    fs::create_dir_all(&dir).unwrap();
    // An older version's script and a missing one.
    fs::write(dir.join("spaces.sh"), "#!/bin/bash\n# old\n").unwrap();

    // Not managed: your bar, nothing written.
    assert!(update_scripts(&paths).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(dir.join("spaces.sh")).unwrap(),
        "#!/bin/bash\n# old\n"
    );

    // Managed: the old and missing ones are rewritten, executable.
    let model = super::super::model_path(&paths, Tool::Bar);
    fs::create_dir_all(model.parent().unwrap()).unwrap();
    fs::write(&model, toml::to_string(&Bar::default()).unwrap()).unwrap();
    let updated = update_scripts(&paths).unwrap();
    assert_eq!(updated.len(), SCRIPTS.len(), "{updated:?}");
    for (name, text) in SCRIPTS {
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), text, "{name}");
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.join(name)).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "{name} executable");
    }
    // Up to date: nothing to do the second time.
    assert!(update_scripts(&paths).unwrap().is_empty());
    // One edited by hand comes back alone.
    fs::write(dir.join("stats.sh"), "edited").unwrap();
    assert_eq!(update_scripts(&paths).unwrap(), vec!["stats.sh"]);
}

#[test]
fn your_icons_win_in_a_safe_generated_file() {
    let icons = BTreeMap::from([
        ("Ollama".to_string(), ":ollama:".to_string()),
        ("Bob's App".to_string(), "★".to_string()),
    ]);
    let script = icons_script(&icons);
    let ask = |app: &str| {
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!(
                "{script}\nicon_result=''; user_icon {}; printf %s \"$icon_result\"",
                super::super::sh_quote(app)
            ))
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(ask("Ollama"), ":ollama:");
    assert_eq!(ask("Bob's App"), "★");
    assert_eq!(ask("Safari"), "");

    assert!(check_icon("Ollama", ":ollama:").is_ok());
    assert!(check_icon("Ollama", "AI").is_ok());
    assert!(check_icon("Ollama", "$(rm)").is_err());
    assert!(check_icon("Ollama", "a b").is_err());
    assert!(check_icon("Ollama", ":ll ama:").is_err());
    assert!(check_icon("", ":ollama:").is_err());

    // Kept in bar.toml and back.
    let bar = Bar {
        icons,
        ..Bar::default()
    };
    let back: Bar = toml::from_str(&toml::to_string(&bar).unwrap()).unwrap();
    assert_eq!(back.icons, bar.icons);
    assert!(
        !toml::to_string(&Bar::default())
            .unwrap()
            .contains("[icons]")
    );
}

#[test]
fn glyph_names_come_from_the_icon_map() {
    let (_h, paths) = home(None);
    assert!(glyphs(&paths).is_empty());
    let map = paths.config_home().join("sketchybar/helpers/icon_map.sh");
    fs::create_dir_all(map.parent().unwrap()).unwrap();
    fs::write(
        &map,
        "case \"$1\" in\n\"Ollama\") icon_result=\":ollama:\" ;;\n\"Zed\") icon_result=\":zed:\" ;;\n\"X\") icon_result=\":zed:\" ;;\n*) icon_result=\":default:\" ;;\nesac",
    )
    .unwrap();
    assert_eq!(glyphs(&paths), vec![":default:", ":ollama:", ":zed:"]);
}

#[test]
fn the_map_says_which_icon_each_app_gets() {
    let (_h, paths) = home(None);
    let apps = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(
        map_icons(&paths, &apps(&["Zed"])).is_empty(),
        "no map, no answer"
    );
    let map = paths.config_home().join("sketchybar/helpers/icon_map.sh");
    fs::create_dir_all(map.parent().unwrap()).unwrap();
    // An older map without the "only when run directly" guard: it maps its own arguments,
    // which must not end up in the answer.
    fs::write(
        &map,
        "function __icon_map() {\n case \"$1\" in\n \"Zed\") icon_result=\":zed:\" ;;\n \"Adobe Bridge\"*) icon_result=\":adobe_bridge:\" ;;\n *) icon_result=\":default:\" ;;\n esac\n}\nfor a in \"$@\"; do __icon_map \"$a\"; printf 'LEAK %s\\n' \"$icon_result\"; done\n",
    )
    .unwrap();
    let got = map_icons(&paths, &apps(&["Zed", "Adobe Bridge 2026", "Rex Beta"]));
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(got["Zed"], ":zed:");
    assert_eq!(got["Adobe Bridge 2026"], ":adobe_bridge:");
    assert_eq!(got["Rex Beta"], ":default:");
    assert!(
        installed_apps(&paths).is_empty(),
        "a fake home lists no apps"
    );
}

/// The line `sketchybar --add item <name> …` and the lines that continue it.
fn command_of(rc: &str, name: &str) -> String {
    let start = rc
        .find(&format!("--add item {name} "))
        .unwrap_or_else(|| panic!("{name}: {rc}"));
    let mut out = String::new();
    for line in rc[start..].lines() {
        out.push_str(line);
        if !line.ends_with('\\') {
            break;
        }
    }
    out
}

fn bluetooth_bar(side: &str, item: Item) -> Bar {
    Bar {
        pills: vec![Pill {
            side: side.into(),
            items: vec![item],
            ..Pill::default()
        }],
        ..Bar::default()
    }
}

/// The Bluetooth item: in the Mac group after Volume, refreshed every minute and after sleep,
/// in no ready layout.
#[test]
fn the_bluetooth_item_renders() {
    let kinds: Vec<KindId> = KINDS.iter().map(|k| k.id).collect();
    let at = kinds.iter().position(|k| *k == KindId::Bluetooth).unwrap();
    assert_eq!(kinds[at - 1], KindId::Volume);
    let kind = KindId::Bluetooth.kind();
    assert_eq!((kind.group, kind.every, kind.single), ("system", 60, true));
    for p in super::presets::PRESETS {
        assert!(!p.kinds.contains(&KindId::Bluetooth), "{}", p.id);
    }

    let (_h, paths) = home(None);
    let bar = bluetooth_bar("right", Item::of(KindId::Bluetooth));
    bar.validate().unwrap();
    let files = render(&paths, &bar).unwrap();
    assert!(files.iter().any(|f| f.path.ends_with("bar/bluetooth.sh")));
    assert!(files.iter().any(|f| f.path.ends_with("bar/rings.js")));
    let rc = &files[0].text;
    let item = command_of(rc, "bluetooth");
    for want in [
        "drawing=off",
        "update_freq=60",
        "LOOK=level PERCENT=1 ",
        "bluetooth.sh\" draw",
        "--subscribe bluetooth system_woke",
    ] {
        assert!(item.contains(want), "{want}: {item}");
    }
}

/// Level: the item's own background is the line under the icon and number; no other items,
/// and the pill's edges stay outside it.
#[test]
fn the_level_looks_line_is_the_items_own_background() {
    let (_h, paths) = home(None);
    for side in ["left", "right"] {
        let bar = bluetooth_bar(side, Item::of(KindId::Bluetooth));
        let rc = render(&paths, &bar).unwrap().remove(0).text;
        assert!(
            !rc.contains("bluetooth.track") && !rc.contains("bluetooth.level"),
            "{rc}"
        );
        assert!(
            rc.contains(&format!("pill pill.{side}.0 bluetooth\n")),
            "{rc}"
        );
        let main = command_of(&rc, "bluetooth");
        let edge = bar.pill.edge;
        let y = bar.pill.height / 2 - 4;
        for want in [
            format!("padding_left={edge} padding_right={edge} "),
            "icon.padding_left=0 ".into(),
            "label.padding_right=0 ".into(),
            "background.height=3 ".into(),
            format!("background.y_offset=-{y} "),
            // SketchyBar centres a background picture and ignores background.y_offset for it.
            format!("background.image.y_offset=-{y} "),
            "background.color=0x00000000".into(),
        ] {
            assert!(main.contains(&want), "{want}: {main}");
        }
    }
}

/// The ring and shape pictures, and the room kept for them, follow the bar's icon size.
#[test]
fn the_bluetooth_picture_follows_the_icon_size() {
    let (_h, paths) = home(None);
    for (icon_size, pic, wide) in [
        (13.5, 16, 18),
        (13.0, 16, 18),
        (15.0, 18, 20),
        (6.0, 8, 9),
        (40.0, 48, 53),
    ] {
        for look in ["ring", "shape"] {
            let mut item = Item::of(KindId::Bluetooth);
            item.look = look.into();
            item.percent = false;
            let mut bar = bluetooth_bar("right", item);
            bar.icon_size = icon_size;
            let rc = render(&paths, &bar).unwrap().remove(0).text;
            let main = command_of(&rc, "bluetooth");
            assert!(main.contains(&format!("LOOK={look} PERCENT=0 ")), "{main}");
            assert!(main.contains(&format!(" PIC={pic} ")), "{main}");
            let width = if look == "ring" { pic } else { wide };
            assert!(main.contains(&format!("icon.width={width} ")), "{main}");
            assert!(
                main.contains(&format!("icon.background.height={pic} ")),
                "{main}"
            );
            assert!(!main.contains("background.y_offset"), "{main}");
            // The ring's glyph sits about 0.3 of its size left of centre (measured on the
            // owner's bar): moved right by that, the item's width unchanged.
            let shift = if look == "ring" {
                (icon_size * 0.7 * 0.3).round() as i32
            } else {
                0
            };
            assert!(
                main.contains(&format!("icon.padding_left={shift} "))
                    && main.contains(&format!("icon.padding_right={} ", -shift)),
                "{look} {icon_size}: {main}"
            );
        }
    }
}

/// `look` and `percent` are checked, set from the CLI's keys and kept in bar.toml; a bar file
/// from 1.3.0 (without them) loads as the level look.
#[test]
fn bluetooth_options_round_trip() {
    let old: Bar = toml::from_str(
        "[[pills]]\nside = \"right\"\n[[pills.items]]\nkind = \"bluetooth\"\n[[pills.items]]\nkind = \"volume\"\n",
    )
    .unwrap();
    old.validate().unwrap();
    assert_eq!(old.pills[0].items[0].look, "level");
    assert!(old.pills[0].items[0].percent);
    // The defaults aren't written, so other bars' files don't change.
    let text = toml::to_string(&Bar::default()).unwrap();
    assert!(
        !text.contains("look =") && !text.contains("percent ="),
        "{text}"
    );

    let (_h, paths) = home(None);
    super::super::set(&paths, Tool::Bar, toml::Value::try_from(&old).unwrap()).unwrap();
    let pair = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
    super::super::set_keys(&paths, Tool::Bar, &pair("look", "ring")).unwrap();
    super::super::set_keys(&paths, Tool::Bar, &pair("percent", "false")).unwrap();
    let file = fs::read_to_string(super::super::model_path(&paths, Tool::Bar)).unwrap();
    assert!(file.contains("look = \"ring\""), "{file}");
    assert!(file.contains("percent = false"), "{file}");
    let saved: Bar = super::super::get(&paths, Tool::Bar)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(saved.pills[0].items[0].look, "ring");
    assert!(!saved.pills[0].items[0].percent);
    for bad in [pair("look", "pie"), pair("percent", "maybe")] {
        assert!(
            super::super::set_keys(&paths, Tool::Bar, &bad).is_err(),
            "{bad:?}"
        );
    }
}

/// A click opens the list: eight row slots and the settings row in the item's popup, closed by a
/// second click or the mouse leaving. A click of your own wins, and `none` does nothing.
#[test]
fn a_click_on_bluetooth_opens_the_list_unless_you_set_your_own() {
    let (_h, paths) = home(None);
    let rc_for = |side: &str, click: &str| {
        let mut item = Item::of(KindId::Bluetooth);
        item.click = click.into();
        render(&paths, &bluetooth_bar(side, item))
            .unwrap()
            .remove(0)
            .text
    };
    for side in ["left", "right"] {
        let rc = rc_for(side, "");
        let main = command_of(&rc, "bluetooth");
        for want in [
            "POPUP=1 ",
            "click_script='sketchybar --set bluetooth popup.drawing=toggle'",
            &format!("popup.align={side}"),
            "popup.background.color=${C_selection/#0xff/0xf0}",
            "popup.background.corner_radius=14",
            "--subscribe bluetooth system_woke mouse.exited.global",
        ] {
            assert!(main.contains(want), "{want}: {main}");
        }
        // Eight slots, added top to bottom.
        assert!(rc.contains("for slot in 1 2 3 4 5 6 7 8; do"), "{rc}");
        let rows = rc
            .find("--add slider bluetooth.row.$slot popup.bluetooth 56 ")
            .unwrap_or_else(|| panic!("rows: {rc}"));
        assert!(rc.find("--add item bluetooth ").unwrap() < rows, "{rc}");
        let settings = rc
            .find("--add item bluetooth.settings popup.bluetooth")
            .unwrap();
        assert!(settings > rows, "the settings row is last");
        assert!(rc.contains("label='Bluetooth settings…'"), "{rc}");
        assert!(rc.contains("com.apple.BluetoothSettings"));
        // Popup items aren't part of the pill.
        let pill = rc.lines().find(|l| l.starts_with("pill pill.")).unwrap();
        assert!(
            !pill.contains("row") && !pill.contains("settings"),
            "{pill}"
        );
        let check = std::process::Command::new("bash")
            .args(["-n", "-c", &rc])
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "{}",
            String::from_utf8_lossy(&check.stderr)
        );
        // A theme switch recolours the list without adding it again.
        let colours = super::recolour::script(&rc, None);
        assert!(colours.contains("popup.background.color="), "{colours}");
        assert!(colours.contains("--set bluetooth.settings"), "{colours}");
        assert!(!colours.contains("--add"), "{colours}");
    }
    for (click, script) in [
        ("open -a Music", Some("click_script='open -a Music'")),
        ("none", None),
    ] {
        let rc = rc_for("right", click);
        let main = command_of(&rc, "bluetooth");
        assert!(main.contains("POPUP=0 "), "{main}");
        assert!(!rc.contains("popup"), "{rc}");
        match script {
            Some(s) => assert!(main.contains(s), "{main}"),
            None => assert!(!main.contains("click_script"), "{main}"),
        }
    }
}

/// Low Power Mode has no SketchyBar event: the Battery pill listens for powerd's notify key
/// (`com.apple.system.lowpowermode`, posted on every change) through one `notifyutil -w`, which
/// triggers `palette_power`. The pill subscribes to it, and the event is added before the items.
#[test]
fn the_battery_pill_redraws_when_low_power_mode_changes() {
    let (_h, paths) = home(None);
    let rc = render(&paths, &bluetooth_bar("right", Item::of(KindId::Battery)))
        .unwrap()
        .remove(0)
        .text;
    let main = command_of(&rc, "battery");
    assert!(
        main.contains("--subscribe battery power_source_change system_woke palette_power"),
        "{main}"
    );
    let event = rc.find("--add event palette_power").expect("event added");
    assert!(event < rc.find("--add item battery ").unwrap(), "{rc}");

    // The script starts the listener once, on a SketchyBar run; each post triggers the event.
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let said = h.path().join("said");
    let stub = |name: &str, body: &str| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    };
    stub(
        "pmset",
        "[ \"$*\" = '-g batt' ] && echo \" -InternalBattery-0\t80%; x\"; exit 0",
    );
    stub(
        "sketchybar",
        &format!("echo \"$*\" >> '{}'", said.display()),
    );
    // Two posts, as powerd sends for one change, then the listener ends.
    stub(
        "notifyutil",
        "[ \"$*\" = '-w com.apple.system.lowpowermode' ] || exit 1\necho com.apple.system.lowpowermode\necho com.apple.system.lowpowermode",
    );
    let script = h.path().join("widgets.sh");
    let text = SCRIPTS.iter().find(|(n, _)| *n == "widgets.sh").unwrap().1;
    fs::write(&script, text).unwrap();
    let run = |sender: Option<&str>| {
        let mut c = std::process::Command::new("bash");
        c.args([script.to_str().unwrap(), "battery"])
            .env_clear()
            .env("HOME", h.path())
            .env("TMPDIR", h.path())
            .env("NAME", "battery")
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()));
        if let Some(s) = sender {
            c.env("SENDER", s);
        }
        assert!(c.status().unwrap().success());
    };
    let triggers = || {
        fs::read_to_string(&said)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == "--trigger palette_power")
            .count()
    };
    // Run by hand (no SENDER, as the other tests do): no listener.
    run(None);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(triggers(), 0);
    run(Some("routine"));
    for _ in 0..40 {
        if triggers() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        triggers(),
        2,
        "{}",
        fs::read_to_string(&said).unwrap_or_default()
    );
    // A redraw the listener caused starts no second listener.
    run(Some("palette_power"));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(triggers(), 2);
}
