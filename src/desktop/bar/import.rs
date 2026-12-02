//! Reading your own sketchybarrc into a [`Bar`].

use std::collections::BTreeMap;
use std::fs;

use super::kinds::{KindId, find_kind};
use super::model::{Bar, Item, Pill, SIDES};
use crate::desktop::Tool;
use crate::paths::Paths;

/// Start from your sketchybarrc: the bar's size, the pills (its brackets)
/// and the items in them that Palette has a pill for, with their clicks and
/// refresh times. Items Palette doesn't know are listed (they stay in the
/// backup). Nothing readable: the default bar.
pub fn import(paths: &Paths) -> (Bar, Vec<String>) {
    let mut warnings = Vec::new();
    let rc_path = Tool::Bar.files(paths).remove(0);
    let Ok(rc) = fs::read_to_string(&rc_path) else {
        return (Bar::default(), warnings);
    };
    let lines = statements(&rc);
    let vars = variables(&lines);
    let mut yours = Yours::default();
    for line in &lines {
        for command in commands(&words(line), &vars) {
            yours.apply(command);
        }
    }
    if let Some(font) = vars.get("FONT") {
        yours.bar.font = font.clone();
    }

    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (_, members) in &yours.brackets {
        let Some(pill) = yours.pill(members, &mut warnings) else {
            continue;
        };
        if pill.side == "right" {
            right.push(pill)
        } else {
            left.push(pill)
        }
    }
    let mut bar = yours.bar;
    if left.is_empty() && right.is_empty() {
        return (bar, warnings);
    }
    bar.pills = left;
    if rc.contains("sketchybar-item.sh") {
        bar.pills.push(Pill::of("right", &[KindId::Palette]));
    }
    // Right brackets were added right to left.
    bar.pills.extend(right.into_iter().rev());

    // The weather city lives in widgets.sh.
    if let Ok(widgets) = fs::read_to_string(rc_path.with_file_name("plugins/widgets.sh")) {
        import_weather(&mut bar, &widgets);
    }
    (bar, warnings)
}

/// What one part of a line in your sketchybarrc does.
enum Command {
    Item {
        name: String,
        side: String,
        click: Option<String>,
    },
    Bracket {
        name: String,
        members: Vec<String>,
    },
    /// `target` is an item, a bracket or [`THE_BAR`].
    Set {
        target: String,
        key: String,
        value: String,
    },
}

const THE_BAR: &str = "--bar";

/// The variables a file sets, unquoted.
fn variables(lines: &[String]) -> BTreeMap<String, String> {
    lines
        .iter()
        .filter_map(|s| {
            let (k, v) = s.split_once('=')?;
            (k.chars().all(|c| c.is_ascii_uppercase() || c == '_') && !k.is_empty())
                .then(|| (k.to_string(), unquote(v)))
        })
        .collect()
}

/// What a line (its words) does: a `sketchybar` command, or the `stat_item` helper.
fn commands(words: &[String], vars: &BTreeMap<String, String>) -> Vec<Command> {
    let word = |i: usize| words.get(i).map(String::as_str);
    if word(0) == Some("stat_item") && words.len() >= 4 {
        return vec![Command::Item {
            name: words[1].clone(),
            side: "left".into(),
            click: Some(resolve(&words[3], vars)),
        }];
    }
    let mut out = Vec::new();
    if word(0) != Some("sketchybar") {
        return out;
    }
    let mut i = 0;
    let mut current: Option<String> = None;
    while i < words.len() {
        match words[i].as_str() {
            "--add" if word(i + 1) == Some("item") => {
                if let (Some(name), Some(side)) = (words.get(i + 2), words.get(i + 3)) {
                    out.push(Command::Item {
                        name: name.clone(),
                        side: side.clone(),
                        click: None,
                    });
                    current = Some(name.clone());
                }
                i += 4;
                continue;
            }
            "--add" if word(i + 1) == Some("bracket") => {
                out.push(Command::Bracket {
                    name: words.get(i + 2).cloned().unwrap_or_default(),
                    members: words
                        .get(i + 3..)
                        .unwrap_or_default()
                        .iter()
                        .take_while(|w| !w.starts_with("--"))
                        .cloned()
                        .collect(),
                });
                i += 3;
                continue;
            }
            "--set" => current = words.get(i + 1).cloned(),
            THE_BAR => current = Some(THE_BAR.into()),
            w => {
                if let (Some(target), Some((key, value))) = (&current, w.split_once('=')) {
                    out.push(Command::Set {
                        target: target.clone(),
                        key: key.into(),
                        value: resolve(value, vars),
                    });
                }
            }
        }
        i += 1;
    }
    out
}

struct YourItem {
    side: String,
    click: Option<String>,
    every: Option<u32>,
}

/// Your bar as far as it was read: the default bar with your sizes, your items and brackets.
#[derive(Default)]
struct Yours {
    bar: Bar,
    items: BTreeMap<String, YourItem>,
    brackets: Vec<(String, Vec<String>)>,
}

impl Yours {
    fn apply(&mut self, command: Command) {
        match command {
            Command::Item { name, side, click } => {
                let every = None;
                self.items.insert(name, YourItem { side, click, every });
            }
            Command::Bracket { name, members } => self.brackets.push((name, members)),
            Command::Set { target, key, value } => {
                if target == THE_BAR {
                    self.set_bar(&key, value);
                } else if self.brackets.iter().any(|(b, _)| *b == target) {
                    let pill = &mut self.bar.pill;
                    match key.as_str() {
                        "background.corner_radius" => {
                            pill.corner_radius = value.parse().unwrap_or(pill.corner_radius)
                        }
                        "background.height" => pill.height = value.parse().unwrap_or(pill.height),
                        _ => {}
                    }
                } else if let Some(item) = self.items.get_mut(&target) {
                    match key.as_str() {
                        "click_script" => item.click = Some(value),
                        "update_freq" => item.every = value.parse().ok(),
                        _ => {}
                    }
                }
            }
        }
    }

    fn set_bar(&mut self, key: &str, value: String) {
        let bar = &mut self.bar;
        match key {
            "position" if ["top", "bottom"].contains(&value.as_str()) => bar.position = value,
            "height" => bar.height = value.parse().unwrap_or(bar.height),
            "y_offset" => bar.y_offset = value.parse().unwrap_or(bar.y_offset),
            "margin" => bar.margin = value.parse().unwrap_or(bar.margin),
            "padding_left" => bar.padding = value.parse().unwrap_or(bar.padding),
            "corner_radius" => bar.corner_radius = value.parse().unwrap_or(0),
            "blur_radius" => bar.blur_radius = value.parse().unwrap_or(0),
            _ => {}
        }
    }

    /// A bracket as a pill; `None` when Palette knows none of its members.
    fn pill(&self, members: &[String], warnings: &mut Vec<String>) -> Option<Pill> {
        let mut items: Vec<Item> = Vec::new();
        let mut side = "left".to_string();
        for m in members {
            let Some(kind) = kind_of(m) else {
                warnings.push(format!("`{m}` in your bar isn't one Palette knows: it's in the backup, add it again as a link or your script"));
                continue;
            };
            if items.iter().any(|i| i.is(kind)) {
                continue;
            }
            let mut item = Item::of(kind);
            if let Some(yours) = self.items.get(m) {
                side = yours.side.clone();
                if kind != KindId::Workspaces {
                    let k = kind.kind();
                    // `open -a "X"` and `open -a 'X'` are the same click.
                    if let Some(c) = &yours.click
                        && words(c) != words(k.click)
                    {
                        item.click = c.clone();
                    }
                    if let Some(e) = yours.every.filter(|e| *e != k.every) {
                        item.every = e;
                    }
                }
            } else if kind == KindId::Workspaces
                && let Some((_, space)) = self.items.iter().find(|(n, _)| n.starts_with("space."))
            {
                side = space.side.clone();
            }
            items.push(item);
        }
        if !SIDES.contains(&side.as_str()) {
            side = "left".into();
        }
        (!items.is_empty()).then(|| Pill {
            side,
            items,
            ..Pill::default()
        })
    }
}

/// The kind an item of yours is, by its name.
fn kind_of(name: &str) -> Option<KindId> {
    if name.starts_with("space.") || name.contains("SPACES") {
        return Some(KindId::Workspaces);
    }
    find_kind(name)
        .filter(|k| k.single && k.id != KindId::Palette)
        .map(|k| k.id)
}

/// The weather's `LOCATION=` and `UNITS=` lines, into the bar's weather item.
fn import_weather(bar: &mut Bar, widgets: &str) {
    let value = |v: &str| unquote(v.split('#').next().unwrap_or("").trim());
    let items = bar.pills.iter_mut().flat_map(|p| p.items.iter_mut());
    for item in items.filter(|i| i.is(KindId::Weather)) {
        for s in statements(widgets) {
            if let Some(v) = s.strip_prefix("LOCATION=") {
                item.location = value(v);
            }
            if let Some(v) = s.strip_prefix("UNITS=") {
                item.units = if value(v) == "F" { "F" } else { "C" }.into();
            }
        }
    }
}

/// Lines joined at `\` continuations, without comments or blank lines.
fn statements(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut acc = String::new();
    for line in text.lines() {
        let t = line.trim();
        if acc.is_empty() && (t.is_empty() || t.starts_with('#')) {
            continue;
        }
        if let Some(head) = t.strip_suffix('\\') {
            acc.push_str(head);
            acc.push(' ');
        } else {
            acc.push_str(t);
            out.push(std::mem::take(&mut acc));
        }
    }
    out
}

/// Shell-ish words: quotes group, and are kept off the word.
fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in s.chars() {
        match (quote, c) {
            (None, '#') if !started => break,
            (None, c) if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (Some(q), c) if c == q => quote = None,
            (_, c) => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

fn unquote(v: &str) -> String {
    words(v).join(" ")
}

/// `$OPEN_AM` → its value.
fn resolve(v: &str, vars: &BTreeMap<String, String>) -> String {
    match v.strip_prefix('$') {
        Some(name) if vars.contains_key(name.trim_matches(['{', '}'])) => {
            vars[name.trim_matches(['{', '}'])].clone()
        }
        _ => v.to_string(),
    }
}
