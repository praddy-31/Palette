//! `rings.js`, the Bluetooth pill's pictures, run for real through `osascript` and read back
//! through `sips` (PNG to a 32-bit BMP, which keeps the alpha channel).
#![cfg(target_os = "macos")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const LOOKS: [&str; 2] = ["ring", "shape"];
const TYPES: [&str; 6] = [
    "headset", "speaker", "keyboard", "mouse", "trackpad", "other",
];
const FILL: &str = "0xff00ff00";
const TRACK: &str = "0xffff0000";
const GREEN: [u8; 3] = [0, 255, 0];
const RED: [u8; 3] = [255, 0, 0];

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/desktop/bar/rings.js")
}

fn run(args: &[&str]) -> Output {
    Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript"])
        .arg(script())
        .args(args)
        .output()
        .unwrap()
}

/// Pixels as RGBA, top row first.
struct Picture {
    width: usize,
    height: usize,
    rgba: Vec<[u8; 4]>,
}

impl Picture {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.rgba[y * self.width + x]
    }

    /// Where the fully painted pixels of `colour` are.
    fn solid(&self, colour: [u8; 3]) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if is_solid(self.at(x, y)) && near(self.at(x, y), colour) {
                    found.push((x, y));
                }
            }
        }
        found
    }

    /// The first fully painted pixel met from each of the four sides, along every row and
    /// column. The outline is the outermost ink (the still details sit inside it), so these
    /// are all pixels of the outline.
    fn outline(&self) -> Vec<[u8; 4]> {
        let (w, h) = (self.width, self.height);
        let mut lines: Vec<Vec<[u8; 4]>> = Vec::new();
        for y in 0..h {
            lines.push((0..w).map(|x| self.at(x, y)).collect());
        }
        for x in 0..w {
            lines.push((0..h).map(|y| self.at(x, y)).collect());
        }
        lines
            .iter()
            .flat_map(|l| {
                [
                    l.iter().find(|p| is_solid(**p)),
                    l.iter().rfind(|p| is_solid(**p)),
                ]
            })
            .flatten()
            .copied()
            .collect()
    }
}

fn is_solid(p: [u8; 4]) -> bool {
    p[3] >= 250
}

fn near(p: [u8; 4], colour: [u8; 3]) -> bool {
    (0..3).all(|i| p[i].abs_diff(colour[i]) <= 12)
}

/// Width and height from the PNG header (the IHDR chunk comes first).
fn png_size(path: &Path) -> (u32, u32) {
    let bytes = fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{}", path.display());
    assert_eq!(&bytes[12..16], b"IHDR");
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap());
    (at(16), at(20))
}

fn decode(png: &Path) -> Picture {
    let bmp = png.with_extension("bmp");
    let out = Command::new("/usr/bin/sips")
        .args(["-s", "format", "bmp"])
        .arg(png)
        .arg("--out")
        .arg(&bmp)
        .output()
        .unwrap();
    assert!(out.status.success(), "sips: {out:?}");
    let b = fs::read(bmp).unwrap();
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let (offset, width) = (u32_at(10) as usize, u32_at(18) as usize);
    let signed_height = u32_at(22) as i32;
    let height = signed_height.unsigned_abs() as usize;
    assert_eq!(b[28], 32, "a picture without an alpha channel");
    let mut rgba = Vec::with_capacity(width * height);
    for y in 0..height {
        // A positive height means the bottom row is stored first.
        let row = if signed_height > 0 { height - 1 - y } else { y };
        for x in 0..width {
            let at = offset + (row * width + x) * 4;
            rgba.push([b[at + 2], b[at + 1], b[at], b[at + 3]]);
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

/// Draws one picture, checking the run is silent and leaves no half-written file behind.
fn draw(dir: &Path, look: &str, kind: &str, percent: u32) -> (PathBuf, Picture) {
    let out = dir.join(format!("{look}-{kind}-{percent}.png"));
    let percent = percent.to_string();
    let o = run(&[
        look,
        kind,
        &percent,
        FILL,
        TRACK,
        out.to_str().unwrap(),
        "18",
    ]);
    assert!(
        o.status.success() && o.stdout.is_empty() && o.stderr.is_empty(),
        "{look} {kind} {percent}: {o:?}"
    );
    assert!(
        !dir.join(format!("{look}-{kind}-{percent}.png.tmp"))
            .exists()
    );
    let picture = decode(&out);
    (out, picture)
}

#[test]
fn bad_arguments_fail_with_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.png");
    let out = out.to_str().unwrap();
    let good = ["ring", "mouse", "50", FILL, TRACK, out, "16"];
    let mut cases: Vec<Vec<&str>> = vec![vec![], good[..6].to_vec()];
    cases.push([&good[..], &["extra"]].concat());
    for (at, bad) in [
        (0, "level"),
        (0, ""),
        (1, "phone"),
        (1, "toString"),
        (1, "__proto__"),
        (2, "101"),
        (2, "-1"),
        (2, "4.5"),
        (2, ""),
        (2, "1+1"),
        (3, "0x00ff00"),
        (3, "0xff00ff0g"),
        (4, "red"),
        (4, "0xffff0000; exit"),
        (5, ""),
        (5, "/nonexistent-folder/x.png"),
        (5, "/"),
        (0, "ring\nshape"),
        (6, "7"),
        (6, "65"),
        (6, "16.5"),
        (6, "-16"),
        (6, "1e1"),
        (6, ""),
    ] {
        let mut args = good.to_vec();
        args[at] = bad;
        cases.push(args);
    }
    // The line's seventh argument is a width, 8 to 640 points.
    for width in ["7", "641", "30.5", ""] {
        cases.push(vec!["line", "mouse", "50", FILL, TRACK, out, width]);
    }
    for args in cases {
        let o = run(&args);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {o:?}");
        assert!(o.stdout.is_empty(), "{args:?}: {o:?}");
        assert!(
            err.starts_with("rings.js: ") && err.trim_end().lines().count() == 1,
            "{args:?}: {err:?}"
        );
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn every_picture_has_the_right_size_clear_corners_and_colours() {
    let dir = tempfile::tempdir().unwrap();
    for look in LOOKS {
        let size = if look == "ring" { (36, 36) } else { (40, 36) };
        for kind in TYPES {
            for percent in [0, 50, 100] {
                let what = format!("{look} {kind} {percent}");
                let (path, p) = draw(dir.path(), look, kind, percent);
                assert_eq!(png_size(&path), size, "{what}");
                let (w, h) = (p.width - 1, p.height - 1);
                for (x, y) in [(0, 0), (w, 0), (0, h), (w, h)] {
                    assert_eq!(p.at(x, y)[3], 0, "{what}: corner {x},{y}");
                }
                let outline = p.outline();
                assert!(outline.len() > 60, "{what}: hardly anything drawn");
                match percent {
                    0 => {
                        assert!(p.solid(GREEN).is_empty(), "{what}: fill colour");
                        assert!(outline.iter().all(|c| near(*c, RED)), "{what}");
                    }
                    100 => {
                        assert!(outline.iter().all(|c| near(*c, GREEN)), "{what}");
                        // No still details in these: no track colour anywhere.
                        if look == "ring" || kind == "headset" || kind == "speaker" {
                            assert!(p.solid(RED).is_empty(), "{what}: track colour");
                        }
                    }
                    _ => {
                        assert!(outline.iter().any(|c| near(*c, GREEN)), "{what}");
                        assert!(outline.iter().any(|c| near(*c, RED)), "{what}");
                    }
                }
                if look == "ring" {
                    // The middle is left for the item's icon glyph.
                    for y in 8..28 {
                        for x in 8..28 {
                            assert_eq!(p.at(x, y)[3], 0, "{what}: middle {x},{y}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_fill_runs_clockwise_from_the_top() {
    let dir = tempfile::tempdir().unwrap();
    for (look, kind) in [("ring", "other"), ("shape", "headset"), ("shape", "mouse")] {
        let (_, p) = draw(dir.path(), look, kind, 25);
        let green = p.solid(GREEN);
        assert!(!green.is_empty());
        // A quarter from the top, clockwise: right of the middle, and on the circle also above
        // it (a shape's quarter by length may run further down). The caps at either end may
        // reach a few pixels over.
        for (x, y) in green {
            assert!(
                x + 3 >= p.width / 2 && (look == "shape" || y <= p.height / 2 + 3),
                "{look} {kind}: fill at {x},{y}"
            );
        }
    }
}

#[test]
fn the_colours_are_the_ones_given_alpha_first() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a.png");
    let o = run(&[
        "ring",
        "other",
        "50",
        "0xFF3366CC",
        "0x80ffffff",
        out.to_str().unwrap(),
        "18",
    ]);
    assert!(o.status.success(), "{o:?}");
    let p = decode(&out);
    assert!(!p.solid([0x33, 0x66, 0xcc]).is_empty());
    // The empty left side is the half-transparent track.
    let left = p.at(2, p.height / 2);
    assert!(
        left[3].abs_diff(0x80) <= 3 && near(left, [255, 255, 255]),
        "{left:?}"
    );
}

fn draw_sized(dir: &Path, look: &str, percent: u32, size: u32) -> (PathBuf, Picture) {
    let out = dir.join(format!("{look}-{percent}-{size}.png"));
    let (percent, size) = (percent.to_string(), size.to_string());
    let o = run(&[
        look,
        "mouse",
        &percent,
        FILL,
        TRACK,
        out.to_str().unwrap(),
        &size,
    ]);
    assert!(
        o.status.success() && o.stdout.is_empty() && o.stderr.is_empty(),
        "{look} {percent} {size}: {o:?}"
    );
    let picture = decode(&out);
    (out, picture)
}

/// The ring's diameter and a shape's height are the size asked for, at twice the pixels; a
/// shape is 10:9 as wide, in whole points. The lines scale with it.
#[test]
fn ring_and_shape_follow_the_size() {
    let dir = tempfile::tempdir().unwrap();
    for (size, ring, shape) in [
        (8, (16, 16), (18, 16)),
        (16, (32, 32), (36, 32)),
        (64, (128, 128), (142, 128)),
    ] {
        let (path, p) = draw_sized(dir.path(), "ring", 100, size);
        assert_eq!(png_size(&path), ring, "{size}");
        // The line is a tenth of the diameter: solid green across about that much at the top.
        let thick = (0..p.height / 2)
            .filter(|y| is_solid(p.at(p.width / 2, *y)))
            .count();
        let want = ring.0 as usize / 10;
        assert!(thick.abs_diff(want) <= 2, "{size}: {thick} for {want}");
        let (path, p) = draw_sized(dir.path(), "shape", 100, size);
        assert_eq!(png_size(&path), shape, "{size}");
        // Scaled to fit: the outline reaches near the top and bottom.
        let green = p.solid(GREEN);
        let top = green.iter().map(|g| g.1).min().unwrap();
        let bottom = green.iter().map(|g| g.1).max().unwrap();
        assert!(
            top <= 4 && bottom + 5 >= p.height,
            "{size}: {top}..{bottom}"
        );
    }
}

/// The level look's line: 3 points high, the width asked for, filled from the left.
#[test]
fn the_line_is_a_bar_filled_from_the_left() {
    let dir = tempfile::tempdir().unwrap();
    for (percent, width) in [(0, 40), (20, 40), (45, 40), (90, 40), (100, 40), (50, 150)] {
        let what = format!("{percent} {width}");
        let (path, p) = draw_sized(dir.path(), "line", percent, width);
        assert_eq!(png_size(&path), (width * 2, 6), "{what}");
        assert!(p.at(0, 0)[3] < 200, "{what}: rounded corners");
        let end = (width * 2 * percent / 100) as usize;
        for y in [2, 3] {
            for x in 2..p.width - 2 {
                // A pixel either side of the boundary may be mixed.
                if x + 1 < end {
                    assert!(
                        near(p.at(x, y), GREEN) && is_solid(p.at(x, y)),
                        "{what} {x}"
                    );
                } else if x > end + 1 || end == 0 {
                    assert!(near(p.at(x, y), RED) && is_solid(p.at(x, y)), "{what} {x}");
                }
            }
        }
    }
}
