//! `bluetooth.sh read` against fixtures, with stub `pmset` and `system_profiler`.
#![cfg(target_os = "macos")]

use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

const SCRIPT: &str = include_str!("bluetooth.sh");

/// What a stub command prints: a fixture, or nothing with a failing exit.
#[derive(Clone, Copy)]
enum Stub<'a> {
    Prints(&'a str),
    Fails,
}
use Stub::{Fails, Prints};

fn fixture(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bluetooth");
    fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn read_with(accps: Stub, profile: Stub, jq: Option<&str>) -> String {
    let h = tempfile::tempdir().unwrap();
    let bin = h.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for (name, args, stub) in [
        ("pmset", "-g accps", accps),
        ("system_profiler", "SPBluetoothDataType -json", profile),
    ] {
        let out = h.path().join(format!("{name}.out"));
        let body = match stub {
            Prints(text) => {
                fs::write(&out, text).unwrap();
                format!("[ \"$*\" = '{args}' ] && cat '{}'", out.display())
            }
            // Half an answer, then an error: none of it may be used.
            Fails => "echo ' -Half (id=9)\t1%; '; exit 1".to_string(),
        };
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let script = h.path().join("bluetooth.sh");
    fs::write(&script, SCRIPT).unwrap();
    let work = h.path().join("work");
    fs::create_dir_all(&work).unwrap();
    let mut command = Command::new("/bin/bash");
    command
        .args([script.to_str().unwrap(), "read"])
        .current_dir(&work)
        .env_clear()
        .env("HOME", h.path())
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()));
    if let Some(jq) = jq {
        command.env("PALETTE_JQ", jq);
    }
    let out = command.output().unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_dir(&work).unwrap().count(),
        0,
        "a device name was run"
    );
    String::from_utf8(out.stdout).expect("names stay valid UTF-8")
}

fn texts(case: &str) -> (String, String) {
    (
        fixture(&format!("{case}.pmset.txt")),
        fixture(&format!("{case}.bluetooth.json")),
    )
}

fn read(case: &str) -> String {
    let (accps, profile) = texts(case);
    read_with(Prints(&accps), Prints(&profile), None)
}

/// `name, type, percent, charging` per line, as the script prints them.
fn lines(rows: &[(&str, &str, &str, u8)]) -> String {
    rows.iter()
        .map(|(n, t, p, c)| format!("{n}\t{t}\t{p}\t{c}\n"))
        .collect()
}

#[test]
fn nothing_connected_prints_nothing() {
    assert_eq!(read("none"), "");
}

#[test]
fn a_headset() {
    assert_eq!(
        read("headset"),
        lines(&[("Example Headset", "headset", "70", 0)])
    );
    assert_eq!(
        read("headset-low"),
        lines(&[("Example Headset", "headset", "20", 0)])
    );
}

#[test]
fn lowest_first() {
    assert_eq!(
        read("headset-keyboard"),
        lines(&[
            ("Example Keyboard", "keyboard", "35", 0),
            ("Example Headset", "headset", "90", 0),
        ])
    );
}

#[test]
fn a_device_with_no_type_and_no_battery_is_skipped() {
    assert_eq!(
        read("phone-no-battery"),
        lines(&[("Example Keyboard", "keyboard", "100", 0)])
    );
}

#[test]
fn a_typed_device_with_no_battery_is_listed() {
    assert_eq!(
        read("speaker"),
        lines(&[("Example Speaker", "speaker", "", 0)])
    );
}

#[test]
fn charging_is_marked() {
    assert_eq!(read("mouse"), lines(&[("Example Mouse", "mouse", "45", 1)]));
}

#[test]
fn earbuds_are_one_line_and_the_case_never_counts() {
    // The case is lowest and charging in both; neither shows.
    assert_eq!(
        read("airpods"),
        lines(&[("Example AirPods", "headset", "60", 0)])
    );
    assert_eq!(
        read("airpods-named-parts"),
        lines(&[("Example Buds", "headset", "55", 1)])
    );
}

#[test]
fn two_devices_with_one_name_stay_two() {
    assert_eq!(
        read("same-name"),
        lines(&[
            ("Example Pad", "trackpad", "30", 0),
            ("Example Pad", "trackpad", "80", 0),
        ])
    );
}

#[test]
fn names_are_data_cleaned_and_capped_at_40_characters() {
    let long = format!("{}🎧", "é".repeat(39));
    assert_eq!(
        read("odd-names"),
        lines(&[
            ("The \"Example\" Buds", "headset", "10", 0),
            ("$(touch x) `touch x`; touch x", "headset", "20", 0),
            ("🎧 Example's Buds", "headset", "30", 0),
            ("OddTab[31mName", "headset", "40", 0),
            (&long, "headset", "50", 0),
        ])
    );
}

#[test]
fn no_battery_goes_last_then_by_name() {
    let profile = r#"{"SPBluetoothDataType":[{"device_connected":[
        {"b quiet":{"device_minorType":"Speaker"}},
        {"A quiet":{"device_minorType":"Gamepad"}},
        {"Zed":{"device_minorType":"Mouse","device_batteryLevelMain":"7%"}}]}]}"#;
    assert_eq!(
        read_with(Prints(""), Prints(profile), None),
        lines(&[
            ("Zed", "mouse", "7", 0),
            ("A quiet", "other", "", 0),
            ("b quiet", "speaker", "", 0),
        ])
    );
}

#[test]
fn a_device_macos_calls_not_connected_is_dropped() {
    let accps = " -Example Spare Speaker (id=5)\t50%; \n";
    let (_, profile) = texts("none");
    assert_eq!(read_with(Prints(accps), Prints(&profile), None), "");
}

#[test]
fn without_system_profiler_the_batteries_still_show() {
    let (accps, _) = texts("headset-keyboard");
    assert_eq!(
        read_with(Prints(&accps), Fails, None),
        lines(&[
            ("Example Keyboard", "other", "35", 0),
            ("Example Headset", "other", "90", 0),
        ])
    );
    let (accps, _) = texts("airpods-named-parts");
    assert_eq!(
        read_with(Prints(&accps), Fails, None),
        lines(&[("Example Buds", "other", "55", 1)])
    );
}

#[test]
fn without_pmset_the_devices_still_show() {
    let (_, profile) = texts("phone-no-battery");
    assert_eq!(
        read_with(Fails, Prints(&profile), None),
        lines(&[("Example Keyboard", "keyboard", "100", 0)])
    );
    let (_, profile) = texts("headset");
    assert_eq!(
        read_with(Fails, Prints(&profile), None),
        lines(&[("Example Headset", "headset", "", 0)])
    );
}

#[test]
fn without_jq_it_reads_like_system_profiler_failed() {
    let (accps, profile) = texts("headset-keyboard");
    assert_eq!(
        read_with(Prints(&accps), Prints(&profile), Some("/nonexistent/jq")),
        read_with(Prints(&accps), Fails, None)
    );
}

#[test]
fn unreadable_json_and_both_commands_failing() {
    let (accps, _) = texts("headset");
    assert_eq!(
        read_with(Prints(&accps), Prints("{ not json"), None),
        lines(&[("Example Headset", "other", "70", 0)])
    );
    assert_eq!(read_with(Fails, Fails, None), "");
}

// ---- drawing (`bluetooth.sh draw`) ----

const GLYPH_HEADSET: &str = "\u{f02cb}";
const GLYPH_SPEAKER: &str = "\u{f04c3}";
const GLYPH_KEYBOARD: &str = "\u{f030c}";
const BOLT: &str = "\u{f0e7}";

/// One drawn state: the `pmset` lines and `system_profiler` devices, as (name, type, percent,
/// charging).
type Dev<'a> = (&'a str, &'a str, Option<u8>, bool);

struct Drawn {
    home: tempfile::TempDir,
    /// `--set <item>` → its `key=value`s, from the last run.
    items: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// Calls of `sketchybar` in the last run.
    calls: usize,
}

impl Drawn {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let h = home.path().display();
        for (name, body) in [
            ("pmset", format!("cat '{h}/pmset.out'")),
            ("system_profiler", format!("cat '{h}/profile.out'")),
            (
                "sketchybar",
                format!("echo run >> '{h}/calls'; printf '%s\\n' \"$@\" >> '{h}/set'"),
            ),
            // The last argument but one is the picture to write.
            (
                "osascript",
                format!(
                    "echo \"$*\" >> '{h}/osa'; [ -f '{h}/osa.fail' ] && exit 1; echo png > \"${{@: -2:1}}\""
                ),
            ),
        ] {
            let p = bin.join(name);
            fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(home.path().join("bluetooth.sh"), SCRIPT).unwrap();
        Drawn {
            home,
            items: Default::default(),
            calls: 0,
        }
    }

    fn run(&mut self, devices: &[Dev], env: &[(&str, &str)]) {
        let h = self.home.path().to_path_buf();
        let accps: String = devices
            .iter()
            .enumerate()
            .filter_map(|(i, (name, _, pct, chg))| {
                let state = if *chg { "charging" } else { "discharging" };
                pct.map(|p| format!(" -{name} (id={i})\t{p}%; {state} present: true\n"))
            })
            .collect();
        let connected: Vec<String> = devices
            .iter()
            .map(|(name, kind, ..)| format!("{{\"{name}\":{{\"device_minorType\":\"{kind}\"}}}}"))
            .collect();
        fs::write(h.join("pmset.out"), accps).unwrap();
        fs::write(
            h.join("profile.out"),
            format!(
                "{{\"SPBluetoothDataType\":[{{\"device_connected\":[{}]}}]}}",
                connected.join(",")
            ),
        )
        .unwrap();
        for f in ["calls", "set", "osa"] {
            let _ = fs::remove_file(h.join(f));
        }
        let mut command = Command::new("/bin/bash");
        command
            .args([h.join("bluetooth.sh").to_str().unwrap(), "draw"])
            .env_clear()
            .env("HOME", &h)
            .env("NAME", "bluetooth")
            .env("PATH", format!("{}:/usr/bin:/bin", h.join("bin").display()))
            .envs([("BLUE", "0xff0000ff"), ("GREY", "0xff808080")])
            .envs([("RED", "0xffff0000"), ("YELLOW", "0xffffff00")])
            .envs([("GREEN", "0xff00ff00"), ("C_text", "0xffeeeeee")])
            .envs([("ICON_KEY", "none"), ("TEXT_KEY", "text")])
            .envs([("LP", "12"), ("RP", "5"), ("CW", "72"), ("ICON_W", "12")])
            .envs([("FACE", "Mono:Bold"), ("SIZE", "13"), ("RING_SIZE", "9")])
            .env("PIC", "16")
            .envs(env.iter().copied());
        let out = command.output().unwrap();
        assert!(out.status.success(), "{:?}", out.status);
        assert!(
            out.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        self.calls = fs::read_to_string(h.join("calls"))
            .unwrap_or_default()
            .lines()
            .count();
        self.items.clear();
        let mut at = String::new();
        let mut words = fs::read_to_string(h.join("set"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>()
            .into_iter();
        while let Some(w) = words.next() {
            if w == "--set" {
                at = words.next().unwrap();
                self.items.entry(at.clone()).or_default();
            } else {
                let (k, v) = w.split_once('=').unwrap_or_else(|| panic!("{w}"));
                self.items.get_mut(&at).unwrap().insert(k.into(), v.into());
            }
        }
    }

    /// A setting of an item in the last run; empty when it wasn't set.
    fn get(&self, item: &str, key: &str) -> &str {
        self.items
            .get(item)
            .and_then(|i| i.get(key))
            .map_or("", String::as_str)
    }

    fn main(&self, key: &str) -> &str {
        self.get("bluetooth", key)
    }

    /// The drawings asked for in the last run.
    fn drawings(&self) -> Vec<String> {
        fs::read_to_string(self.home.path().join("osa"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn cache(&self) -> std::path::PathBuf {
        self.home.path().join("Library/Caches/palette/bluetooth")
    }
}

const HEADSET_85: Dev = ("Buds", "Headset", Some(85), false);
const HEADSET_45: Dev = ("Buds", "Headset", Some(45), false);
const HEADSET_12: Dev = ("Buds", "Headset", Some(12), false);
const CHARGING_45: Dev = ("Buds", "Headset", Some(45), true);
const NO_BATTERY: Dev = ("Box", "Speaker", None, false);

#[test]
fn every_look_hides_when_nothing_is_connected() {
    for look in ["level", "ring", "shape"] {
        let mut d = Drawn::new();
        d.run(&[], &[("LOOK", look), ("PERCENT", "1")]);
        assert_eq!(d.main("drawing"), "off", "{look}");
        assert_eq!(d.drawings(), Vec::<String>::new(), "{look}");
        assert_eq!(d.items.len(), 1, "{look}: {:?}", d.items);
    }
}

/// The level look's picture, as `draw` names it.
fn line_file(d: &Drawn, pct: u8, fill: &str, width: u32) -> String {
    d.cache()
        .join(format!("line-{pct}-{fill}-0x38eeeeee-{width}.png"))
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn level_shows_the_number_over_a_line_in_the_band_colour() {
    let mut d = Drawn::new();
    // ICON_W 12 + 3 + two digits of 7.2 (15) = 30 points of line.
    for (dev, bucket, colour) in [
        (HEADSET_85, 85, "0xff00ff00"),
        (HEADSET_45, 45, "0xffffff00"),
        (HEADSET_12, 10, "0xffff0000"),
    ] {
        // The number stays whatever PERCENT says.
        d.run(&[dev], &[("LOOK", "level"), ("PERCENT", "0")]);
        assert_eq!(d.main("drawing"), "on");
        assert_eq!(d.main("icon"), GLYPH_HEADSET);
        assert_eq!(d.main("icon.color"), "0xff0000ff");
        assert_eq!(d.main("icon.padding_right"), "3");
        assert_eq!(d.main("label"), dev.2.unwrap().to_string());
        assert_eq!(d.main("label.color"), "0xffeeeeee");
        assert_eq!(d.main("width"), "", "as wide as what it shows");
        let file = line_file(&d, bucket, colour, 30);
        assert_eq!(d.main("background.drawing"), "on");
        assert_eq!(d.main("background.image"), file);
        assert_eq!(d.main("background.image.scale"), "0.5");
        assert_eq!(d.main("background.image.drawing"), "on");
        // The picture holds the track too, so the colour under it stays clear.
        assert_eq!(d.main("background.color"), "0x00000000");
        let asked = d.drawings();
        let want = format!(
            "-l JavaScript {}/rings.js line headset {bucket} {colour} 0x38eeeeee ",
            d.home.path().display()
        );
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].starts_with(&want) && asked[0].ends_with(".png 30"),
            "{}",
            asked[0]
        );
        assert_eq!(d.items.len(), 1, "no other item");
        assert_eq!(d.calls, 1, "one batch, so nothing flickers");
        d.run(&[dev], &[("LOOK", "level")]);
        assert!(d.drawings().is_empty(), "cached");
        assert_eq!(d.main("background.image"), file);
    }
    // Another width is another picture: three digits.
    d.run(&[("B", "Headset", Some(100), false)], &[("LOOK", "level")]);
    assert_eq!(
        d.main("background.image"),
        line_file(&d, 100, "0xff00ff00", 37)
    );
}

#[test]
fn level_charging_and_no_battery() {
    let mut d = Drawn::new();
    d.run(&[CHARGING_45], &[("LOOK", "level")]);
    assert_eq!(d.main("label"), format!("{BOLT} 45"));
    assert_eq!(d.main("label.color"), "0xff00ff00");
    // The bolt and its space widen the line; it keeps its band colour.
    assert_eq!(
        d.main("background.image"),
        line_file(&d, 45, "0xffffff00", 44)
    );
    d.run(&[NO_BATTERY], &[("LOOK", "level")]);
    assert_eq!(d.main("drawing"), "on");
    assert_eq!(d.main("icon"), GLYPH_SPEAKER);
    assert_eq!(d.main("label.drawing"), "off");
    assert_eq!(d.main("icon.padding_right"), "0");
    assert_eq!(d.main("background.drawing"), "off");
    assert!(d.drawings().is_empty());
}

#[test]
fn a_line_that_fails_leaves_the_track_and_says_the_level_by_colour() {
    let mut d = Drawn::new();
    fs::write(d.home.path().join("osa.fail"), "").unwrap();
    d.run(&[HEADSET_12], &[("LOOK", "level")]);
    assert_eq!(d.main("background.drawing"), "on");
    assert_eq!(d.main("background.color"), "0x38eeeeee");
    assert_eq!(d.main("background.image.drawing"), "off");
    assert_eq!(d.main("icon.color"), "0xffff0000");
}

#[test]
fn the_pill_shows_the_lowest_device() {
    for look in ["level", "ring", "shape"] {
        let mut d = Drawn::new();
        d.run(
            &[HEADSET_85, ("Keys", "Keyboard", Some(12), false)],
            &[("LOOK", look), ("PERCENT", "1")],
        );
        assert_eq!(d.main("label"), "12", "{look}");
        if look == "shape" {
            assert!(d.drawings()[0].contains(" shape keyboard 10 "), "{look}");
        } else {
            assert_eq!(d.main("icon"), GLYPH_KEYBOARD, "{look}");
        }
    }
}

#[test]
fn the_band_edges() {
    let mut d = Drawn::new();
    for (pct, colour) in [
        (0, "0xffff0000"),
        (19, "0xffff0000"),
        (20, "0xffffff00"),
        (59, "0xffffff00"),
        (60, "0xff00ff00"),
        (100, "0xff00ff00"),
    ] {
        d.run(&[("B", "Headset", Some(pct), false)], &[("LOOK", "level")]);
        // At 0 % too: the picture is then the track alone.
        let want = format!(" line headset {} {colour} ", pct / 5 * 5);
        assert!(d.drawings()[0].contains(&want), "{pct}: {:?}", d.drawings());
    }
}

#[test]
fn ring_and_shape_draw_a_picture_once_and_set_it() {
    for (look, track) in [("ring", "0x38eeeeee"), ("shape", "0x59eeeeee")] {
        let mut d = Drawn::new();
        for (dev, bucket, colour) in [
            (HEADSET_85, "85", "0xff00ff00"),
            (HEADSET_45, "45", "0xffffff00"),
            (HEADSET_12, "10", "0xffff0000"),
        ] {
            d.run(&[dev], &[("LOOK", look), ("PERCENT", "1")]);
            let file = d
                .cache()
                .join(format!("{look}-headset-{bucket}-{colour}-{track}-16.png"));
            let asked = d.drawings();
            assert_eq!(asked.len(), 1, "{look} {bucket}");
            let want = format!(
                "-l JavaScript {}/rings.js {look} headset {bucket} {colour} {track} ",
                d.home.path().display()
            );
            assert!(asked[0].starts_with(&want), "{}", asked[0]);
            assert!(asked[0].ends_with(".png 16"), "{}", asked[0]);
            assert!(file.is_file(), "{}", file.display());
            assert_eq!(d.main("icon.background.image"), file.to_str().unwrap());
            assert_eq!(d.main("icon.background.image.scale"), "0.5");
            assert_eq!(d.main("icon.background.drawing"), "on");
            let (icon, font) = if look == "ring" {
                (GLYPH_HEADSET, "Mono:Bold:9")
            } else {
                (" ", "Mono:Bold:13")
            };
            assert_eq!(d.main("icon"), icon);
            assert_eq!(d.main("icon.font"), font);
            assert_eq!(d.main("icon.color"), "0xffeeeeee");
            assert_eq!(d.main("label"), dev.2.unwrap().to_string());
            assert_eq!(d.main("label.drawing"), "on");
            // The second look finds it in the cache.
            d.run(&[dev], &[("LOOK", look), ("PERCENT", "1")]);
            assert!(d.drawings().is_empty(), "{look} {bucket}");
            assert_eq!(d.main("icon.background.image"), file.to_str().unwrap());
        }
        // A new icon size is a new picture.
        d.run(&[HEADSET_85], &[("LOOK", look), ("PIC", "20")]);
        assert!(d.drawings()[0].ends_with(".png 20"), "{:?}", d.drawings());
        assert!(d.main("icon.background.image").ends_with("-20.png"));
        fs::remove_file(d.main("icon.background.image")).unwrap();
        // Nothing half-written is left behind.
        assert_eq!(fs::read_dir(d.cache()).unwrap().count(), 3);
    }
}

#[test]
fn ring_and_shape_percent_off_charging_and_no_battery() {
    for look in ["ring", "shape"] {
        let mut d = Drawn::new();
        d.run(&[HEADSET_45], &[("LOOK", look), ("PERCENT", "0")]);
        assert_eq!(d.main("label.drawing"), "off", "{look}");
        d.run(&[CHARGING_45], &[("LOOK", look), ("PERCENT", "0")]);
        assert_eq!(d.main("label"), BOLT, "{look}");
        assert_eq!(d.main("label.color"), "0xff00ff00");
        assert_eq!(d.main("label.drawing"), "on");
        d.run(&[CHARGING_45], &[("LOOK", look), ("PERCENT", "1")]);
        assert_eq!(d.main("label"), format!("{BOLT} 45"), "{look}");
        d.run(&[NO_BATTERY], &[("LOOK", look), ("PERCENT", "1")]);
        assert_eq!(d.main("icon"), GLYPH_SPEAKER);
        assert_eq!(d.main("icon.font"), "Mono:Bold:13");
        assert_eq!(d.main("icon.color"), "0xff0000ff");
        assert_eq!(d.main("icon.background.drawing"), "off");
        assert_eq!(d.main("label.drawing"), "off");
        assert!(d.drawings().is_empty());
    }
}

#[test]
fn a_drawing_that_fails_leaves_the_glyph() {
    let mut d = Drawn::new();
    fs::write(d.home.path().join("osa.fail"), "").unwrap();
    d.run(&[HEADSET_12], &[("LOOK", "shape"), ("PERCENT", "0")]);
    assert_eq!(d.main("icon"), GLYPH_HEADSET);
    assert_eq!(
        d.main("icon.color"),
        "0xffff0000",
        "the level is still said"
    );
    assert_eq!(d.main("icon.background.drawing"), "off");
    assert_eq!(fs::read_dir(d.cache()).unwrap().count(), 0);
}

#[test]
fn the_picture_cache_keeps_the_newest_hundred() {
    let mut d = Drawn::new();
    let cache = d.cache();
    fs::create_dir_all(&cache).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for i in 0..120u64 {
        let f = fs::File::create(cache.join(format!("old-{i:03}.png"))).unwrap();
        f.set_modified(old + std::time::Duration::from_secs(i))
            .unwrap();
    }
    d.run(&[HEADSET_45], &[("LOOK", "ring")]);
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 100);
    assert!(!cache.join("old-000.png").exists(), "the oldest went");
    assert!(cache.join("old-119.png").exists());
    assert!(
        cache
            .join("ring-headset-45-0xffffff00-0x38eeeeee-16.png")
            .exists()
    );
}

// ---- the list on click ----

/// `n` devices, lowest first: `Device 1` at 10 %, `Device 2` at 15 %, …
fn many(n: u8) -> Vec<(String, u8)> {
    (1..=n)
        .map(|i| (format!("Device {i}"), 5 + 5 * i))
        .collect()
}

fn run_many(d: &mut Drawn, n: u8, env: &[(&str, &str)]) {
    let owned = many(n);
    let devices: Vec<Dev> = owned
        .iter()
        .map(|(name, p)| (name.as_str(), "Mouse", Some(*p), false))
        .collect();
    d.run(&devices, env);
}

#[test]
fn the_list_fills_its_eight_rows_and_hides_the_spare_ones() {
    for (n, shown) in [(1u8, 1), (6, 6), (8, 8), (9, 8)] {
        let mut d = Drawn::new();
        run_many(&mut d, n, &[("LOOK", "level"), ("POPUP", "1")]);
        for slot in 1..=8u8 {
            let row = format!("bluetooth.row.{slot}");
            let want = if slot <= shown { "on" } else { "off" };
            assert_eq!(d.get(&row, "drawing"), want, "{n}: {row}");
        }
        assert!(!d.items.contains_key("bluetooth.row.9"));
        let first = "bluetooth.row.1";
        assert_eq!(d.get(first, "icon"), "\u{f037d}  Device 1");
        assert_eq!(d.get(first, "icon.color"), "0xffeeeeee");
        assert_eq!(d.get(first, "slider.percentage"), "10");
        assert_eq!(d.get(first, "slider.highlight_color"), "0xffff0000");
        assert_eq!(d.get(first, "slider.background.color"), "0x2eeeeeee");
        assert_eq!(d.get(first, "label"), "10%");
        assert_eq!(d.get(first, "label.color"), "0xffff0000");
        assert_eq!(d.calls, 1, "one batch, so an open list doesn't flicker");
        assert_eq!(d.main("popup.drawing"), "", "opening it is the click's");
    }
}

#[test]
fn more_devices_than_rows_are_counted_in_the_last() {
    let mut d = Drawn::new();
    run_many(&mut d, 9, &[("LOOK", "ring"), ("POPUP", "1")]);
    assert_eq!(d.get("bluetooth.row.7", "icon"), "\u{f037d}  Device 7");
    let last = "bluetooth.row.8";
    assert_eq!(d.get(last, "icon"), "+2 more");
    assert_eq!(d.get(last, "icon.color"), "0xff808080");
    assert_eq!(d.get(last, "label"), "");
    assert_eq!(d.get(last, "slider.percentage"), "0");
    assert_eq!(d.get(last, "slider.background.color"), "0x00000000");
}

#[test]
fn a_row_says_charging_no_battery_and_cuts_long_names() {
    let mut d = Drawn::new();
    let long = "A headset with a very long name";
    d.run(
        &[
            (long, "Headset", Some(45), true),
            ("Box", "Speaker", None, false),
        ],
        &[("LOOK", "level"), ("POPUP", "1")],
    );
    let (a, b) = ("bluetooth.row.1", "bluetooth.row.2");
    assert_eq!(
        d.get(a, "icon"),
        format!("{GLYPH_HEADSET}  A headset with a ve…")
    );
    assert_eq!(d.get(a, "label"), format!("{BOLT} 45%"));
    assert_eq!(d.get(a, "label.color"), "0xff00ff00");
    assert_eq!(d.get(a, "slider.highlight_color"), "0xffffff00");
    assert_eq!(d.get(b, "label"), "—");
    assert_eq!(d.get(b, "label.color"), "0xff808080");
    assert_eq!(d.get(b, "slider.percentage"), "0");
    assert_eq!(d.get(b, "slider.background.color"), "0x00000000");
}

#[test]
fn no_devices_closes_the_list() {
    let mut d = Drawn::new();
    d.run(&[], &[("LOOK", "level"), ("POPUP", "1")]);
    assert_eq!(d.main("drawing"), "off");
    assert_eq!(d.main("popup.drawing"), "off");
}

#[test]
fn without_a_list_no_row_is_set() {
    let mut d = Drawn::new();
    run_many(&mut d, 3, &[("LOOK", "level"), ("POPUP", "0")]);
    assert!(
        d.items.keys().all(|k| !k.contains(".row.")),
        "{:?}",
        d.items
    );
}

#[test]
fn the_mouse_leaving_closes_the_list_without_reading_devices() {
    let mut d = Drawn::new();
    run_many(
        &mut d,
        3,
        &[
            ("LOOK", "level"),
            ("POPUP", "1"),
            ("SENDER", "mouse.exited.global"),
        ],
    );
    assert_eq!(d.items.len(), 1);
    assert_eq!(d.items["bluetooth"].len(), 1);
    assert_eq!(d.main("popup.drawing"), "off");
}
