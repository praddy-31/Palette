//! What the Bar page shows next to each item: the value the real bar
//! shows right now (`sketchybar --query <item>`), and why an item can't work on this Mac
//! ("needs macmon", "Habit Tracker isn't set up here").

use std::collections::BTreeMap;

use super::{Bar, KINDS, KindId, find_kind};
use crate::paths::Paths;
use crate::system;
use crate::targets::has_program;

/// The label each item of `bar` shows on the running bar, by item kind. Only items the bar
/// holds once (they keep the kind as their SketchyBar name), not the workspaces (many slots).
/// Empty when SketchyBar isn't running, or in a fake home (tests never ask the real bar).
pub fn values(paths: &Paths, bar: &Bar) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if paths.is_fake() || !system::is_running("sketchybar") {
        return out;
    }
    for item in bar.pills.iter().flat_map(|p| &p.items) {
        let Some(kind) = find_kind(&item.kind) else {
            continue;
        };
        if !kind.single || kind.id == KindId::Workspaces || out.contains_key(kind.id.as_str()) {
            continue;
        }
        if let Ok(json) = system::run("sketchybar", &["--query", kind.id.as_str()])
            && let Some(mut label) = label_of(&json)
            && {
                if kind.id == KindId::Bluetooth {
                    // The number only: the app's font may not have the charging bolt.
                    label = label
                        .trim_start_matches(|c: char| !c.is_ascii_digit())
                        .into();
                }
                !label.is_empty()
            }
        {
            out.insert(kind.id.as_str().to_string(), label);
        }
    }
    out
}

/// `label.value` from SketchyBar's `--query` JSON, without a JSON library: the first
/// `"value": "…"` after `"label"`.
pub fn label_of(json: &str) -> Option<String> {
    let rest = &json[json.find("\"label\"")?..];
    let rest = &rest[rest.find("\"value\"")? + 7..];
    let rest = rest
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push(' '),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Why an item can't work (fully) on this Mac, by kind; kinds that work aren't listed.
pub fn needs(paths: &Paths) -> BTreeMap<String, String> {
    let macmon = has_program("macmon");
    let support = paths.home().join("Library/Application Support");
    let mut out = BTreeMap::new();
    use KindId::*;
    for k in KINDS {
        let note = match k.id {
            Temp | Gputemp | Pwr if !macmon => "needs macmon (Get the tools)",
            Gpu if !macmon => "raw reading only: Busy needs macmon",
            Workspaces if !has_program("aerospace") => "needs AeroSpace",
            Habits
                if !support
                    .join("local.habit.tracker/native-model.json")
                    .is_file() =>
            {
                "Habit Tracker isn't set up on this Mac"
            }
            Dispatch if !support.join("Dispatch/status.json").is_file() => {
                "Dispatch isn't set up on this Mac"
            }
            Nowplaying if system::palette_app_file("Contents/MacOS/palette-beats").is_none() => {
                "play/pause and beat lines need the Palette app (the title works without it)"
            }
            Workspaces | FrontApp | Palette | Clock | Battery | BatteryTime | Volume
            | Bluetooth | Brightness | Weather | Habits | Dispatch | Nowplaying | Cpu | Gpu
            | Temp | Gputemp | Pwr | Mem | Disk | Vpn | Net | Link | Script => continue,
        };
        out.insert(k.id.as_str().to_string(), note.to_string());
    }
    out
}

/// Whether an app an item reads from is on this Mac (the Your apps preset keeps only those).
pub fn have(paths: &Paths, kind: &str) -> bool {
    !matches!(
        find_kind(kind).map(|k| k.id),
        Some(KindId::Habits | KindId::Dispatch)
    ) || !needs(paths).contains_key(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_comes_out_of_sketchybars_json() {
        let json = r#"{ "name": "cpu", "icon": { "value": "x" }, "label": { "value": "12 °C \"hot\"", "color": "0xff" } }"#;
        assert_eq!(label_of(json).as_deref(), Some("12 °C \"hot\""));
        assert_eq!(label_of("{}"), None);
    }
}
