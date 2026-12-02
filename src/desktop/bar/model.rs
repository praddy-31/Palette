//! `desktop/bar.toml`: the bar, its pills and their items, how pills move, and what is allowed.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::icons::check_icon;
use super::kinds::{Kind, KindId, find_kind};
use super::presets;

/// Where a pill can sit, in SketchyBar's words. Left and centre items are
/// added left to right, right items right to left.
pub(super) const SIDES: [&str; 3] = ["left", "center", "right"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: String,
    /// Shell command a click runs; empty: the kind's own; `none`: nothing.
    pub click: String,
    /// Refresh in seconds; 0: the kind's own.
    pub every: u32,
    /// Links and scripts: the icon (a Nerd Font glyph or text).
    pub icon: String,
    /// Links and scripts: the text.
    pub label: String,
    /// Clock: `date` format, `%a %d %H:%M`.
    pub format: String,
    /// Weather: city or `lat,lon`; empty guesses from your IP.
    pub location: String,
    /// Weather: `C` or `F`.
    pub units: String,
    /// Your script: its path.
    pub path: String,
    /// Workspaces: the apps' icons on each.
    pub show_apps: bool,
    /// Workspaces: hide empty ones you're not on.
    pub hide_empty: bool,
    /// Workspaces: every display's bar shows all of them (off: each shows
    /// the workspaces on that display).
    pub all_displays: bool,
    /// Disk: shown from this % full.
    pub disk_at: u8,
    /// GPU: `busy` (macmon's share of time busy, steady) or `raw` (the GPU driver's
    /// "Device Utilization %", jumps between 0 and ~50 at rest). Without macmon: raw.
    pub gpu: String,
    /// Bluetooth: `level` (icon, number, a line under them), `ring` (the icon in a ring) or
    /// `shape` (the device's outline as the ring).
    #[serde(skip_serializing_if = "is_level")]
    pub look: String,
    /// Bluetooth, `ring` and `shape`: the number beside the picture (`level` always has it).
    #[serde(skip_serializing_if = "is_true")]
    pub percent: bool,
    /// Hidden while Performance mode's "Slower bar" part is on.
    #[serde(skip_serializing_if = "is_false")]
    pub hide_in_performance: bool,
    /// Now playing: beat lines that move with what the Mac plays (Palette's helper).
    #[serde(skip_serializing_if = "is_true")]
    pub beats: bool,
    /// Now playing: the title's width, in characters; 0: the icon only.
    #[serde(skip_serializing_if = "is_default_width")]
    pub width: u8,
    /// Now playing: a longer title scrolls (true) or is cut with … (false).
    #[serde(skip_serializing_if = "is_true")]
    pub scroll: bool,
    /// Now playing: what a click does unless `click` says otherwise: `toggle` (play/pause) or `open`
    /// (the player).
    #[serde(skip_serializing_if = "is_toggle")]
    pub action: String,
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_default_width(v: &u8) -> bool {
    *v == NOWPLAYING_WIDTH
}

fn is_level(v: &String) -> bool {
    v == "level"
}

fn is_toggle(v: &String) -> bool {
    v == "toggle"
}

/// Now playing's title width by default, in characters.
pub const NOWPLAYING_WIDTH: u8 = 24;
/// Beat lines in the now-playing pill.
pub const BEAT_LINES: u8 = 5;

impl Default for Item {
    fn default() -> Self {
        Self {
            kind: String::new(),
            click: String::new(),
            every: 0,
            icon: String::new(),
            label: String::new(),
            format: "%a %d %H:%M".into(),
            location: String::new(),
            units: "C".into(),
            path: String::new(),
            show_apps: true,
            hide_empty: false,
            all_displays: false,
            disk_at: 80,
            gpu: "busy".into(),
            look: "level".into(),
            percent: true,
            hide_in_performance: false,
            beats: true,
            width: NOWPLAYING_WIDTH,
            scroll: true,
            action: "toggle".into(),
        }
    }
}

impl Item {
    pub fn of(kind: KindId) -> Self {
        Self {
            kind: kind.as_str().into(),
            ..Self::default()
        }
    }

    pub fn is(&self, kind: KindId) -> bool {
        self.kind == kind.as_str()
    }

    pub(super) fn kind(&self) -> &'static Kind {
        find_kind(&self.kind).expect("validated")
    }

    pub(super) fn every(&self) -> u32 {
        if self.every > 0 {
            self.every
        } else {
            self.kind().every
        }
    }

    pub(super) fn click(&self) -> Option<String> {
        match self.click.as_str() {
            "none" => None,
            "" if self.kind().click.is_empty() => None,
            "" => Some(self.kind().click.to_string()),
            mine => Some(mine.to_string()),
        }
    }
}

/// A rounded group of items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pill {
    /// `left`, `center` or `right`. Centre pills sit in the middle of the screen
    /// (behind the notch on a MacBook screen that has one).
    pub side: String,
    /// Left to right, as you see them.
    pub items: Vec<Item>,
    /// This pill's own colour (a theme colour name), `none` for no background; empty: the
    /// bar's pill colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub colour: String,
    /// This pill's own opacity, 0 to 100; unset: the bar's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<u8>,
}

impl Default for Pill {
    fn default() -> Self {
        Self {
            side: "left".into(),
            items: Vec::new(),
            colour: String::new(),
            opacity: None,
        }
    }
}

impl Pill {
    pub fn of(side: &str, kinds: &[KindId]) -> Self {
        Self {
            side: side.into(),
            items: kinds.iter().map(|&k| Item::of(k)).collect(),
            ..Self::default()
        }
    }

    /// `background.color=…` for this pill: its own colour and opacity, else the bar's.
    /// `None`: no background at all.
    pub(super) fn background(&self, look: &PillLook) -> Option<String> {
        match self.colour.as_str() {
            "none" => None,
            "" => Some(argb(&look.colour, self.opacity.unwrap_or(look.opacity))),
            own => Some(argb(own, self.opacity.unwrap_or(look.opacity))),
        }
    }

    /// Whether this pill looks different from the bar's pills.
    pub(super) fn own_look(&self) -> bool {
        !self.colour.is_empty() || self.opacity.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillLook {
    pub height: u32,
    pub corner_radius: u32,
    /// Theme colour name.
    pub colour: String,
    /// 0 to 100.
    pub opacity: u8,
    pub border_width: u32,
    pub border_colour: String,
    /// Space between pills.
    pub gap: u32,
    /// Space inside a pill's ends.
    pub edge: u32,
}

impl Default for PillLook {
    fn default() -> Self {
        Self {
            height: 30,
            corner_radius: 14,
            colour: "selection".into(),
            opacity: 94,
            border_width: 0,
            border_colour: "accent".into(),
            gap: 6,
            edge: 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    /// `top` or `bottom`.
    pub position: String,
    pub height: u32,
    /// Distance from the screen edge.
    pub y_offset: i32,
    /// Space left and right of the bar.
    pub margin: u32,
    pub padding: u32,
    pub corner_radius: u32,
    pub blur_radius: u32,
    /// Theme colour behind the whole bar; empty: none (only the pills show).
    pub background: String,
    pub background_opacity: u8,
    pub font: String,
    /// `Bold`, `Medium`, `Regular`, …
    pub font_style: String,
    pub icon_size: f64,
    pub label_size: f64,
    /// Theme colour of icons.
    pub icon_colour: String,
    /// Theme colour of text.
    pub text_colour: String,
    pub pill: PillLook,
    /// How often the stats (CPU … network) refresh, in seconds.
    pub stats_every: u32,
    pub pills: Vec<Pill>,
    /// Your icon per app (`palette desktop bar icon`): app name as AeroSpace shows
    /// it → a glyph of the icon font (`:ollama:`) or a few characters. Wins over the icon map.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub icons: BTreeMap<String, String>,
}

impl Default for Bar {
    /// The default bar: workspaces and stats on the left; habits and a
    /// status pill on the right, with Palette's theme pill.
    fn default() -> Self {
        let pill = Pill::of;
        Self {
            position: "top".into(),
            height: 36,
            y_offset: 4,
            margin: 0,
            padding: 10,
            corner_radius: 0,
            blur_radius: 0,
            background: String::new(),
            background_opacity: 100,
            font: "JetBrainsMono Nerd Font".into(),
            font_style: "Bold".into(),
            icon_size: 13.0,
            label_size: 12.0,
            icon_colour: "blue".into(),
            text_colour: "bright_foreground".into(),
            pill: PillLook::default(),
            stats_every: 5,
            pills: vec![
                pill("left", &[KindId::Workspaces]),
                pill("left", presets::INFO),
                pill("right", &[KindId::Palette]),
                pill("right", &[KindId::Habits]),
                pill("right", presets::STATUS),
            ],
            icons: BTreeMap::new(),
        }
    }
}

/// Where [`Bar::move_pill`] puts a pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// At the end of `left`, `center` or `right`.
    End(String),
    /// Just before this pill (an index into `pills`), on its side.
    Before(usize),
    /// One place right (1) or left (-1) on screen; at the end of its side it
    /// moves into the next side (left, centre, right) without passing a pill.
    Step(i32),
}

impl std::str::FromStr for Place {
    type Err = anyhow::Error;
    /// `left`, `center` (or `centre`), `right`, `next` (one place right), `prev`.
    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "next" => Place::Step(1),
            "prev" => Place::Step(-1),
            "centre" => Place::End("center".into()),
            s if SIDES.contains(&s) => Place::End(s.into()),
            _ => bail!("`{s}`: say left, center, right, next or prev"),
        })
    }
}

impl Bar {
    /// Indexes into `pills` in the order they appear on screen: the left
    /// pills, the centre ones, then the right ones.
    pub fn screen_order(&self) -> Vec<usize> {
        SIDES
            .iter()
            .flat_map(|side| (0..self.pills.len()).filter(move |&i| self.pills[i].side == *side))
            .collect()
    }

    /// The pill `what` names: its number on screen (1 is the leftmost, as
    /// `palette desktop bar pills` lists them) or an item it holds (`habits`).
    pub fn find_pill(&self, what: &str) -> Result<usize> {
        let order = self.screen_order();
        if let Ok(n) = what.parse::<usize>() {
            return match order.get(n.wrapping_sub(1)) {
                Some(&i) => Ok(i),
                None => bail!("there are {} pills; {n} isn't one", order.len()),
            };
        }
        let found: Vec<usize> = order
            .into_iter()
            .filter(|&i| self.pills[i].items.iter().any(|it| it.kind == what))
            .collect();
        match found[..] {
            [i] => Ok(i),
            [] => bail!("no pill holds `{what}` (see palette desktop bar pills)"),
            _ => {
                bail!("several pills hold `{what}`: use its number from palette desktop bar pills")
            }
        }
    }

    /// Move pill `from` (an index into `pills`); returns where it ended up.
    pub fn move_pill(&mut self, from: usize, to: Place) -> Result<usize> {
        if from >= self.pills.len() {
            bail!("there is no pill {from}");
        }
        let side = self.pills[from].side.clone();
        let (side, before) = match to {
            Place::End(side) => {
                if !SIDES.contains(&side.as_str()) {
                    bail!("a pill's side is left, center or right");
                }
                (side, None)
            }
            Place::Before(i) => {
                if i >= self.pills.len() {
                    bail!("there is no pill {i}");
                }
                if i == from {
                    return Ok(from);
                }
                (self.pills[i].side.clone(), Some(i))
            }
            Place::Step(by) => {
                let mine: Vec<usize> = (0..self.pills.len())
                    .filter(|&i| self.pills[i].side == side)
                    .collect();
                let at = mine.iter().position(|&i| i == from).unwrap_or(0) as i32;
                if let Some(&next) = usize::try_from(at + by).ok().and_then(|j| mine.get(j)) {
                    self.pills.swap(from, next);
                    return Ok(next);
                }
                let s = SIDES.iter().position(|s| *s == side).unwrap_or(0) as i32 + by;
                let Some(next) = usize::try_from(s).ok().and_then(|s| SIDES.get(s)) else {
                    return Ok(from); // already at the screen's edge
                };
                // The next side's near end: its first pill going right, its last going left.
                let first = self.pills.iter().position(|p| p.side == *next);
                (next.to_string(), if by > 0 { first } else { None })
            }
        };
        let target = before.map(|i| (self.pills[i].clone(), i));
        let mut pill = self.pills.remove(from);
        pill.side = side.clone();
        let to = match target {
            // The target slid down one if the moved pill was above it.
            Some((_, i)) => i - usize::from(from < i),
            None => match self.pills.iter().rposition(|p| p.side == side) {
                Some(last) => last + 1,
                // An empty side: after the sides before it, so the file reads left to right.
                None => {
                    let later = &SIDES[SIDES.iter().position(|s| *s == side).unwrap_or(0) + 1..];
                    self.pills
                        .iter()
                        .position(|p| later.contains(&p.side.as_str()))
                        .unwrap_or(self.pills.len())
                }
            },
        };
        self.pills.insert(to, pill);
        Ok(to)
    }

    fn movable(&self, p: usize) -> Result<&Pill> {
        let Some(pill) = self.pills.get(p) else {
            bail!("there is no pill {p}");
        };
        if pill.items.iter().any(|i| i.is(KindId::Palette)) {
            bail!("Palette's theme pill can't be split, merged or copied");
        }
        Ok(pill)
    }

    /// Split pill `p` before its item `at`: the items from `at` on make a new pill just
    /// right of it, with the same look. Returns the new pill's index.
    pub fn split_pill(&mut self, p: usize, at: usize) -> Result<usize> {
        let pill = self.movable(p)?;
        if at == 0 || at >= pill.items.len() {
            bail!(
                "split between two items: 1 to {}",
                pill.items.len().saturating_sub(1)
            );
        }
        let mut new = pill.clone();
        new.items = self.pills[p].items.split_off(at);
        self.pills.insert(p + 1, new);
        Ok(p + 1)
    }

    /// Merge pill `p` with the next pill on its side (the one right of it on screen); the
    /// merged pill keeps `p`'s look. Returns its index.
    pub fn merge_pill(&mut self, p: usize) -> Result<usize> {
        self.movable(p)?;
        let side = self.pills[p].side.clone();
        let Some(next) = (p + 1..self.pills.len()).find(|&i| self.pills[i].side == side) else {
            bail!("no pill right of it on the same side to merge with");
        };
        self.movable(next)?;
        let items = self.pills.remove(next).items;
        self.pills[p].items.extend(items);
        Ok(p)
    }

    /// A copy of pill `p` just right of it, without the items the bar can hold only once
    /// (the clock, the workspaces…). Returns the copy's index.
    pub fn duplicate_pill(&mut self, p: usize) -> Result<usize> {
        let mut new = self.movable(p)?.clone();
        new.items
            .retain(|i| find_kind(&i.kind).is_some_and(|k| !k.single));
        if new.items.is_empty() {
            bail!("everything in this pill can be in the bar only once, so a copy would be empty");
        }
        self.pills.insert(p + 1, new);
        Ok(p + 1)
    }
}

impl Bar {
    pub fn validate(&self) -> Result<()> {
        if !["top", "bottom"].contains(&self.position.as_str()) {
            bail!("position is top or bottom");
        }
        for (app, glyph) in &self.icons {
            check_icon(app, glyph)?;
        }
        let n = |v: u32, lo: u32, hi: u32, what: &str| -> Result<()> {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                bail!("{what} is {lo} to {hi}, not {v}")
            }
        };
        n(self.height, 10, 80, "height")?; // small bars are your call: the Bar page warns
        n(self.margin, 0, 400, "margin")?;
        n(self.padding, 0, 100, "padding")?;
        n(self.corner_radius, 0, 40, "corner_radius")?;
        n(self.blur_radius, 0, 100, "blur_radius")?;
        n(self.pill.height, 6, 80, "pill height")?;
        n(self.pill.corner_radius, 0, 40, "pill corner_radius")?;
        n(self.pill.border_width, 0, 6, "pill border_width")?;
        n(self.pill.gap, 0, 60, "pill gap")?;
        n(self.pill.edge, 0, 40, "pill edge")?;
        n(self.stats_every, 1, 600, "stats_every")?;
        if !(-40..=200).contains(&self.y_offset) {
            bail!("y_offset is -40 to 200");
        }
        if self.pill.opacity > 100 || self.background_opacity > 100 {
            bail!("opacity is 0 to 100");
        }
        if !(6.0..=40.0).contains(&self.icon_size) || !(6.0..=40.0).contains(&self.label_size) {
            bail!("font sizes are 6 to 40");
        }
        let plain = |s: &str| !s.is_empty() && !s.contains(['"', '\'', '\\', '$', '`', '\n', ':']);
        if !plain(&self.font) || !plain(&self.font_style) {
            bail!("font and font_style: a name, without quotes, $ or :");
        }
        for key in [
            &self.icon_colour,
            &self.text_colour,
            &self.pill.colour,
            &self.pill.border_colour,
        ] {
            colour(key)?;
        }
        if !self.background.is_empty() {
            colour(&self.background)?;
        }
        let mut seen = Vec::new();
        for pill in &self.pills {
            if !SIDES.contains(&pill.side.as_str()) {
                bail!("a pill's side is left, center or right");
            }
            if !pill.colour.is_empty() && pill.colour != "none" {
                colour(&pill.colour)?;
            }
            if pill.opacity.is_some_and(|o| o > 100) {
                bail!("a pill's opacity is 0 to 100");
            }
            for item in &pill.items {
                let Some(kind) = find_kind(&item.kind) else {
                    bail!("`{}` is not something a pill can hold", item.kind);
                };
                if kind.single {
                    if seen.contains(&kind.id) {
                        bail!("{} is in the bar twice", kind.name);
                    }
                    seen.push(kind.id);
                }
                if kind.id == KindId::Palette && pill.items.len() > 1 {
                    bail!("the Palette item has a pill of its own");
                }
                validate_item(item, kind)?;
            }
        }
        Ok(())
    }
}

fn validate_item(item: &Item, kind: &Kind) -> Result<()> {
    if item.click.contains('\n') || item.icon.contains('\n') || item.label.contains('\n') {
        bail!("{}: one line only", kind.name);
    }
    if item.every > 86_400 {
        bail!("{}: refresh at most once a day (86400 s)", kind.name);
    }
    use KindId::*;
    match kind.id {
        Clock => {
            let ok = !item.format.is_empty()
                && item
                    .format
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " %:/-.,".contains(c));
            if !ok {
                bail!("clock format: letters, digits, spaces and % : / - . , only");
            }
        }
        Weather => {
            if !["C", "F"].contains(&item.units.as_str()) {
                bail!("weather units are C or F");
            }
            if !item
                .location
                .chars()
                .all(|c| c.is_alphanumeric() || " ,.-".contains(c))
            {
                bail!("weather location: a city name or lat,lon");
            }
        }
        Disk if !(1..=100).contains(&item.disk_at) => bail!("disk_at is 1 to 100"),
        Nowplaying if item.width != 0 && !(6..=80).contains(&item.width) => {
            bail!("now playing's width is 6 to 80 characters, or 0 for the icon only")
        }
        Nowplaying if !["toggle", "open"].contains(&item.action.as_str()) => {
            bail!("now playing's click is toggle (play/pause) or open (the player)")
        }
        Gpu if !["busy", "raw"].contains(&item.gpu.as_str()) => {
            bail!("gpu is busy or raw (not `{}`)", item.gpu)
        }
        Bluetooth if !["level", "ring", "shape"].contains(&item.look.as_str()) => {
            bail!(
                "bluetooth's look is level, ring or shape (not `{}`)",
                item.look
            )
        }
        Link if item.icon.is_empty() && item.label.is_empty() => {
            bail!("a link needs an icon or a label")
        }
        Link if item.click.is_empty() || item.click == "none" => {
            bail!("a link needs something to open")
        }
        Script if item.path.trim().is_empty() || item.path.contains('\n') => {
            bail!("your script: the path to it")
        }
        Workspaces | FrontApp | Palette | Battery | BatteryTime | Volume | Bluetooth
        | Brightness | Habits | Dispatch | Cpu | Temp | Gputemp | Pwr | Mem | Vpn | Net | Disk
        | Nowplaying | Gpu | Link | Script => {}
    }
    Ok(())
}

fn colour(key: &str) -> Result<()> {
    crate::theme::colour_key(key)
        .map(|_| ())
        .ok_or_else(|| anyhow::anyhow!("`{key}` is not a theme colour"))
}

/// `${C_selection/#0xff/0xf0}`: a theme colour with its alpha.
pub(super) fn argb(key: &str, opacity: u8) -> String {
    let alpha = ((u32::from(opacity) * 255 + 50) / 100) as u8;
    format!("${{C_{key}/#0xff/0x{alpha:02x}}}")
}
