//! The bar as files: sketchybarrc, the pill scripts and the app icons.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use super::icons::{ICONS_FILE, icons_script};
use super::kinds::{KindId, glyph};
use super::model::{BEAT_LINES, Bar, Item, Pill, SIDES, argb};
use super::{SCRIPTS, beat_range, scripts_dir, with_fallback_colours};
use crate::desktop::{File, Tool, sh_quote};
use crate::paths::Paths;

/// Workspace slots in the bar: more than AeroSpace's 9 shortcuts, plus a
/// few for extra displays and named workspaces.
pub const SLOTS: u8 = 12;

/// A Bluetooth ring's diameter and shape's height per point of icon size. The app's fit warning
/// uses the same factor: `BLUETOOTH_PICTURE` in `app/ui/desktop-logic.js`.
const BLUETOOTH_PICTURE: f64 = 1.2;

/// Device rows in the Bluetooth item's list (`ROWS` in `bluetooth.sh`).
const BLUETOOTH_ROWS: u8 = 8;
/// What the list's last row opens.
const BLUETOOTH_SETTINGS: &str = "open 'x-apple.systempreferences:com.apple.BluetoothSettings'";

/// Where the theme pill goes among the bar's items.
enum Anchor {
    After(String),
    Before(String),
    /// Alone on its side.
    First,
}

/// sketchybarrc and the pill scripts.
pub fn render(paths: &Paths, bar: &Bar) -> Result<Vec<File>> {
    let saved = crate::settings::load(paths).unwrap_or_default();
    let perf = saved.performance;
    // The weather pill's place is Schedule's, so one place changes both;
    // without one there, the item's own (older bars have "Singapore" there), else the city
    // the Mac's time zone suggests (Open-Meteo can't guess from the internet address).
    let place = saved
        .schedule
        .location()
        .ok()
        .map(|(lat, lon, _)| format!("{lat:.4},{lon:.4}"));
    let zone_city = crate::schedule::suggest_city().map(|c| format!("{:.4},{:.4}", c.lat, c.lon));
    let view = performance_view(bar, &perf);
    let mut state = RenderState {
        paths,
        bar: &view,
        slower: perf.stats_now(),
        place,
        zone_city,
        out: String::new(),
        events: BTreeSet::new(),
        counters: BTreeMap::new(),
        stats: Vec::new(),
        stats_side: None,
        gpu_mode: "busy",
        want_palette: None,
        last_added: None,
        members: Vec::new(),
    };
    state.header();
    for side in SIDES {
        state.side(side);
    }
    state.stats_dispatcher();
    state.theme_pill();
    state.line("sketchybar --update");
    // Events go before the items that subscribe to them.
    let events_block: String = state
        .events
        .iter()
        .map(|e| format!("sketchybar --add event {e}\n"))
        .collect();
    let marker = "\npill() {";
    let rc = state
        .out
        .replacen(marker, &format!("\n{events_block}{}", &marker[1..]), 1);
    let rc = with_fallback_colours(paths, rc);

    let dir = scripts_dir(paths);
    let mut files = vec![File {
        path: Tool::Bar.files(paths).remove(0),
        text: rc,
        executable: true,
    }];
    for (name, text) in SCRIPTS {
        files.push(File {
            path: dir.join(name),
            text: text.into(),
            executable: true,
        });
    }
    files.push(File {
        path: dir.join(ICONS_FILE),
        text: icons_script(&bar.icons),
        executable: false,
    });
    Ok(files)
}

/// Time left in Performance mode, unless you set its refresh yourself (3× would be 360 s).
const PERFORMANCE_TIME_LEFT_EVERY: u32 = 600;

/// The bar as Performance mode draws it: this changes what is written, never the saved settings.
fn performance_view(bar: &Bar, perf: &crate::settings::Performance) -> Bar {
    let mut view = bar.clone();
    if perf.bar_now() {
        // No blur, and nothing see-through (the pills' and the bar's colours fully opaque).
        view.blur_radius = 0;
        view.pill.opacity = 100;
        view.background_opacity = 100;
    }
    if perf.stats_now() {
        use crate::settings::{
            PERFORMANCE_MAX_EVERY, PERFORMANCE_PILL_TIMES, PERFORMANCE_STATS_TIMES,
        };
        view.stats_every = (view.stats_every * PERFORMANCE_STATS_TIMES).min(PERFORMANCE_MAX_EVERY);
        for item in view.pills.iter_mut().flat_map(|p| p.items.iter_mut()) {
            let every = item.every();
            if every > 0 && !item.is(KindId::Clock) {
                item.every = if item.every == 0 && item.is(KindId::BatteryTime) {
                    PERFORMANCE_TIME_LEFT_EVERY
                } else {
                    (every * PERFORMANCE_PILL_TIMES).min(PERFORMANCE_MAX_EVERY)
                };
            }
        }
        // Items marked "Hide in Performance mode" aren't written; a pill left empty goes.
        for pill in &mut view.pills {
            pill.items
                .retain(|i| !i.hide_in_performance || i.is(KindId::Palette));
        }
    }
    view
}

/// What the steps of [`render`] share while they write the bar file.
struct RenderState<'a> {
    paths: &'a Paths,
    bar: &'a Bar,
    /// Performance mode's "Slower bar".
    slower: bool,
    /// Where the weather is: Schedule's place.
    place: Option<String>,
    /// The city the Mac's time zone suggests.
    zone_city: Option<String>,
    out: String,
    events: BTreeSet<&'static str>,
    counters: BTreeMap<KindId, usize>,
    stats: Vec<(KindId, u8)>,
    stats_side: Option<&'static str>,
    gpu_mode: &'a str,
    /// Where Palette's theme pill goes: after the item added just before it
    /// on its side, or before the next pill's gap when it comes first.
    want_palette: Option<(&'static str, Anchor)>,
    /// The item added last on this side.
    last_added: Option<String>,
    /// The items of the pill being written.
    members: Vec<String>,
}

/// One item and its place in its pill.
struct Slot<'a> {
    item: &'a Item,
    side: &'static str,
    /// Its name on SketchyBar.
    name: String,
    left_end: bool,
    right_end: bool,
    /// How its line starts: added and about to be set.
    add: String,
    /// How its settings end: the click, and the padding of the pill's ends when it is at one.
    tail: String,
}

/// ` icon.padding_left=12` when the item is at that end of its pill.
fn edge_padding(key: &str, at_end: bool, edge: u32) -> String {
    if at_end {
        format!(" {key}={edge}")
    } else {
        String::new()
    }
}

/// A title's width in points, so the pill keeps its size whatever plays: Nerd Fonts are
/// monospaced, 0.6 of the text size a character.
fn title_width(chars: u8, size: f64) -> u32 {
    (f64::from(chars) * size * 0.6).ceil() as u32
}

fn click_script(command: &str) -> String {
    format!(" click_script={}", sh_quote(command))
}

impl<'a> RenderState<'a> {
    fn line(&mut self, s: impl AsRef<str>) {
        self.out.push_str(s.as_ref());
        self.out.push('\n');
    }

    fn script(&self, name: &str) -> String {
        format!(
            "\"{}\"",
            self.paths.for_shell(&scripts_dir(self.paths).join(name))
        )
    }

    /// The bar itself, the item defaults and the `pill` and `gap` helpers.
    fn header(&mut self) {
        let (paths, bar) = (self.paths, self.bar);
        self.line("#!/bin/bash");
        self.line("# SketchyBar, built by Palette from ~/.config/palette/desktop/bar.toml.");
        self.line(
            "# Change it in Palette (Settings → Bar) or with `palette desktop bar`; edits made",
        );
        self.line("# here are replaced on the next change. Your own file comes back with");
        self.line("# `palette desktop bar release`.");
        self.line("");
        self.line("export PATH=\"$PATH:/opt/homebrew/bin\"");
        if let Some(block) = crate::wiring::palette_block(paths, "sketchybar") {
            self.line(block);
        }
        self.line(format!("FONT={}", sh_quote(&bar.font)));
        self.line("");
        let background = if bar.background.is_empty() {
            "0x00000000".to_string()
        } else {
            argb(&bar.background, bar.background_opacity)
        };
        self.line(format!(
            "sketchybar --bar position={} display=all height={} y_offset={} margin={} corner_radius={} blur_radius={} \\\n  color={background} padding_left={p} padding_right={p} shadow=off",
            bar.position,
            bar.height,
            bar.y_offset,
            bar.margin,
            bar.corner_radius,
            bar.blur_radius,
            p = bar.padding
        ));
        self.line(format!(
            "sketchybar --default icon.font=\"$FONT:{s}:{:.1}\" label.font=\"$FONT:{s}:{:.1}\" \\\n  icon.color=$C_{t} label.color=$C_{t} padding_left=3 padding_right=3 \\\n  icon.padding_left=5 icon.padding_right=3 label.padding_left=0 label.padding_right=5",
            bar.icon_size,
            bar.label_size,
            s = bar.font_style,
            t = bar.text_colour
        ));
        self.line("");
        let p = &bar.pill;
        self.line(format!(
            "pill() {{ sketchybar --add bracket \"$1\" \"${{@:2}}\" --set \"$1\" background.color={} \\\n  background.corner_radius={} background.height={} background.border_width={} background.border_color=$C_{}; }}",
            argb(&p.colour, p.opacity),
            p.corner_radius,
            p.height,
            p.border_width,
            p.border_colour
        ));
        self.line(format!(
            "gap() {{ sketchybar --add item \"$1\" \"$2\" --set \"$1\" width={} padding_left=0 padding_right=0 icon.drawing=off label.drawing=off; }}",
            p.gap
        ));
    }

    /// Every pill of one side, in the order SketchyBar adds them.
    fn side(&mut self, side: &'static str) {
        // Right-hand items are added right to left.
        let mut pills: Vec<&Pill> = self.bar.pills.iter().filter(|p| p.side == side).collect();
        if side == "right" {
            pills.reverse();
        }
        let mut first = true;
        self.last_added = None;
        for (n, pill) in pills.iter().enumerate() {
            if pill.items.iter().any(|i| i.is(KindId::Palette)) {
                // Added by Palette's own item file, below, then moved here.
                let anchor = match &self.last_added {
                    Some(prev) => Anchor::After(prev.clone()),
                    None => Anchor::First,
                };
                self.want_palette = Some((side, anchor));
                first = false;
                continue;
            }
            if pill.items.is_empty() {
                continue;
            }
            if !first {
                let gap = format!("gap.{side}.{n}");
                self.line(format!("gap {gap} {side}"));
                if let Some((s, a @ Anchor::First)) = &mut self.want_palette
                    && *s == side
                {
                    *a = Anchor::Before(gap.clone());
                }
                self.last_added = Some(gap);
            }
            first = false;
            self.line("");
            self.pill(side, n, pill);
        }
    }

    fn pill(&mut self, side: &'static str, n: usize, pill: &'a Pill) {
        self.members = Vec::new();
        let mut items: Vec<&Item> = pill.items.iter().collect();
        if side == "right" {
            items.reverse();
        }
        let count = items.len();
        for (i, item) in items.into_iter().enumerate() {
            // The pill's visual ends: outermost left and right.
            let (left_end, right_end) = if side == "right" {
                (i + 1 == count, i == 0)
            } else {
                (i == 0, i + 1 == count)
            };
            self.item(item, side, left_end, right_end);
        }
        let p = &self.bar.pill;
        self.line(format!("pill pill.{side}.{n} {}", self.members.join(" ")));
        if pill.own_look() {
            self.line(match pill.background(p) {
                Some(c) => format!("sketchybar --set pill.{side}.{n} background.color={c}"),
                None => format!("sketchybar --set pill.{side}.{n} background.drawing=off"),
            });
        }
    }

    fn item(&mut self, item: &'a Item, side: &'static str, left_end: bool, right_end: bool) {
        let k = item.kind();
        let idx = self.counters.entry(k.id).or_insert(0);
        *idx += 1;
        let name = if k.single {
            k.id.as_str().to_string()
        } else {
            format!("{}.{}", k.id.as_str(), idx)
        };
        let edge = self.bar.pill.edge;
        let s = Slot {
            item,
            side,
            left_end,
            right_end,
            add: format!("sketchybar --add item {name} {side} --set {name}"),
            tail: format!(
                "{}{}{}",
                item.click().map(|c| click_script(&c)).unwrap_or_default(),
                edge_padding("icon.padding_left", left_end, edge),
                edge_padding("label.padding_right", right_end, edge)
            ),
            name,
        };
        use KindId::*;
        match k.id {
            Workspaces => return self.workspaces(&s),
            Nowplaying => return self.now_playing(&s),
            Cpu | Gpu | Temp | Gputemp | Pwr | Mem | Disk | Vpn | Net => self.stat(&s),
            Clock => self.clock(&s),
            Battery | BatteryTime | Volume | Brightness | Weather => self.widget(&s),
            Bluetooth => return self.bluetooth(&s),
            Habits => self.counter(&s, "habits.sh", "habit_tracker_update"),
            Dispatch => self.counter(&s, "dispatch.sh", "dispatch_update"),
            FrontApp => self.front_app(&s),
            Link => self.link(&s),
            Script => self.own_script(&s),
            // Its pill is written by `theme_pill`.
            Palette => {}
        }
        self.last_added = Some(s.name.clone());
        self.members.push(s.name);
    }

    fn workspaces(&mut self, s: &Slot<'a>) {
        let Slot { item, side, .. } = s;
        let bar = self.bar;
        let p = &bar.pill;
        // Slots, filled by spaces.sh with whatever workspaces
        // AeroSpace has (kept ones, ones with windows, a new
        // display's): items can't be added into a pill later.
        let mut ids: Vec<u8> = (1..=SLOTS).collect();
        if *side == "right" {
            ids.reverse();
        }
        let list = ids.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
        self.events.insert("aerospace_workspace_change");
        self.line(format!("for slot in {list}; do"));
        self.line(format!(
            "  sketchybar --add item space.$slot {side} --set space.$slot drawing=off icon.color=$GREY \\\n    icon.padding_left=8 icon.padding_right=8 label.font=\"sketchybar-app-font:Regular:14.0\" label.y_offset=-1 \\\n    label.padding_right=8 label.drawing=off background.color=$C_{ic} background.corner_radius=8 \\\n    background.height={h} background.drawing=off padding_left=1 padding_right=1",
            ic = bar.icon_colour,
            h = p.height.saturating_sub(8).max(10)
        ));
        self.line("done");
        let env = format!(
            "SLOTS={SLOTS} SHOW_APPS={} HIDE_EMPTY={} ALL_DISPLAYS={} TEXT_KEY={} bash {}",
            u8::from(item.show_apps),
            u8::from(item.hide_empty),
            u8::from(item.all_displays),
            bar.text_colour,
            self.script("spaces.sh")
        );
        self.line(format!(
            "sketchybar --add item space_dispatcher {side} --set space_dispatcher drawing=off update_freq={} \\\n  script={} --subscribe space_dispatcher aerospace_workspace_change front_app_switched display_change",
            item.every(),
            sh_quote(&env)
        ));
        self.members
            .extend((1..=SLOTS).map(|i| format!("space.{i}")));
        self.last_added = Some("space_dispatcher".into());
    }

    /// One figure; `stats_dispatcher` fills them all.
    fn stat(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        let kind = s.item.kind().id;
        self.stats.push((kind, s.item.disk_at));
        if kind == KindId::Gpu {
            self.gpu_mode = s.item.gpu.as_str();
        }
        self.stats_side.get_or_insert(s.side);
        let extra = match kind {
            KindId::Disk | KindId::Vpn => " drawing=off",
            KindId::Net => " label.width=38 label.align=right",
            _ => "",
        };
        self.line(format!(
            "{add} icon={} icon.color=$C_{} label=\"--\" \\\n  padding_left=1 padding_right=1 icon.padding_left=4 icon.padding_right=2 label.padding_right=4{extra}{tail}",
            sh_quote(glyph(kind)),
            self.bar.icon_colour
        ));
    }

    fn clock(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        let cmd = format!(
            "sketchybar --set $NAME label=\"$(date \"+{}\")\"",
            s.item.format
        );
        self.line(format!(
            "{add} icon={} icon.color=$C_{} update_freq={} \\\n  script={}{tail}",
            sh_quote(glyph(KindId::Clock)),
            self.bar.icon_colour,
            s.item.every(),
            sh_quote(&cmd)
        ));
    }

    /// The items `widgets.sh` fills.
    fn widget(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        let item = s.item;
        let k = item.kind();
        let env = if k.id == KindId::Weather {
            let at = self
                .place
                .as_deref()
                .or(Some(item.location.as_str()).filter(|l| !l.trim().is_empty()))
                .or(self.zone_city.as_deref())
                .unwrap_or("");
            format!("LOCATION=\"{at}\" UNITS={} ", item.units)
        } else {
            String::new()
        };
        let cmd = format!(
            "{env}ICON_KEY={} bash {} {}",
            self.bar.icon_colour,
            self.script("widgets.sh"),
            k.id.as_str()
        );
        let freq = if k.every > 0 {
            format!(" update_freq={}", item.every())
        } else {
            String::new()
        };
        let events = match k.id {
            // Low Power Mode has no SketchyBar event: widgets.sh triggers this one (from powerd's
            // notify key) when it changes.
            KindId::Battery => {
                self.events.insert("palette_power");
                "power_source_change system_woke palette_power"
            }
            KindId::BatteryTime => "power_source_change system_woke",
            KindId::Volume => "volume_change",
            KindId::Brightness => "brightness_change",
            _ => "system_woke",
        };
        self.line(format!(
            "{add} label=\"--\"{freq} \\\n  script={}{tail} \\\n  --subscribe {} {events}",
            sh_quote(&cmd),
            s.name
        ));
    }

    /// An app's count, filled by its own script and redrawn on the app's event.
    fn counter(&mut self, s: &Slot<'a>, script: &str, event: &'static str) {
        let Slot { add, tail, .. } = s;
        self.events.insert(event);
        let cmd = format!(
            "ICON_KEY={} bash {}",
            self.bar.icon_colour,
            self.script(script)
        );
        self.line(format!(
            "{add} label=\"--\" update_freq={} script={}{tail} \\\n  --subscribe {} {event} system_woke",
            s.item.every(),
            sh_quote(&cmd),
            s.name
        ));
    }

    fn front_app(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        self.line(format!(
            "{add} icon.font=\"sketchybar-app-font:Regular:14.0\" icon.color=$C_{} \\\n  label.max_chars=16 script={}{tail} --subscribe {} front_app_switched",
            self.bar.icon_colour,
            sh_quote(&format!("bash {}", self.script("front_app.sh"))),
            s.name
        ));
    }

    fn now_playing(&mut self, s: &Slot<'a>) {
        let Slot { item, side, .. } = s;
        let bar = self.bar;
        let p = &bar.pill;
        // Beat lines (Palette's helper sets their heights) left of the title on screen;
        // the feeder shows both only while something plays. No beat lines while
        // Performance mode's "Slower bar" is on.
        let beats = item.beats && !self.slower;
        let (low, _) = beat_range(bar);
        let ic = &bar.icon_colour;
        let click = match item.click.as_str() {
            "none" => String::new(),
            "" => {
                // Play/pause needs the app's library (perl loads it).
                let media =
                    crate::system::palette_app_file("Contents/Frameworks/libpalette-media.dylib")
                        .map(|p| format!("MEDIA=\"{}\" ", self.paths.for_shell(&p)))
                        .unwrap_or_default();
                click_script(&format!(
                    "{media}bash {} {}",
                    self.script("nowplaying.sh"),
                    item.action
                ))
            }
            mine => click_script(mine),
        };
        let width = title_width(item.width, bar.label_size);
        let cmd = format!(
            "WIDTH={} SCROLL={} BEATS={} BOX={width} FONT=\"{}\" STYLE=\"{}\" SIZE={} bash {}",
            item.width,
            u8::from(item.scroll),
            if beats { BEAT_LINES } else { 0 },
            bar.font,
            bar.font_style,
            bar.label_size,
            self.script("nowplaying.sh")
        );
        let title_left = edge_padding("icon.padding_left", s.left_end && !beats, p.edge);
        // The title is an item of its own, so it slides behind the pill's edges and not over the
        // icon. The icon keeps the title as a hidden label (the Bar page reads it).
        let icon_right = edge_padding("icon.padding_right", s.right_end && item.width == 0, p.edge);
        let icon = format!(
            "sketchybar --add item nowplaying {side} --set nowplaying drawing=off icon={} icon.color=$C_{ic} \\\n  label.drawing=off update_freq=60 script={}{click}{title_left}{icon_right} \\\n  --subscribe nowplaying system_woke",
            sh_quote(glyph(KindId::Nowplaying)),
            sh_quote(&cmd)
        );
        let title = format!(
            "sketchybar --add item nowplaying.title {side} --set nowplaying.title drawing=off icon.drawing=off \\\n  label.width={width} label.padding_left=0 label.padding_right=0 padding_left=0 padding_right={}{click}",
            if s.right_end { p.edge } else { 5 }
        );
        let beat = |b: u8| {
            let left = if b == 1 && s.left_end { p.edge } else { 1 };
            format!(
                "sketchybar --add item beat.{b} {side} --set beat.{b} drawing=off width=3 icon.drawing=off label.drawing=off \\\n  background.drawing=on background.color=$C_{ic} background.height={low} background.corner_radius=1 padding_left={left} padding_right=1{click}"
            )
        };
        let mut order: Vec<(String, String)> = if beats {
            (1..=BEAT_LINES)
                .map(|b| (format!("beat.{b}"), beat(b)))
                .collect()
        } else {
            Vec::new()
        };
        order.push(("nowplaying".into(), icon));
        if item.width > 0 {
            order.push(("nowplaying.title".into(), title));
        }
        if *side == "right" {
            order.reverse(); // added right to left
        }
        for (n, text) in order {
            self.line(text);
            self.members.push(n.clone());
            self.last_added = Some(n);
        }
    }

    /// The Bluetooth item, filled by `bluetooth.sh draw` (hidden until a device is connected).
    /// The `level` look's line is the item's own background, near the pill's bottom: it is as
    /// wide as the icon and number, on either side of the bar.
    fn bluetooth(&mut self, s: &Slot<'a>) {
        let Slot {
            item,
            side,
            name,
            add,
            tail,
            ..
        } = s;
        let bar = self.bar;
        let edge = bar.pill.edge;
        let level = item.look == "level";
        // A click you set yourself wins over the list; `none` is nothing.
        let list = item.click.is_empty();
        // The space at the item's two sides: the pill's edge at an end of the pill.
        let lp = if s.left_end { edge } else { 5 };
        let rp = if s.right_end { edge } else { 5 };
        let size = bar.icon_size;
        // The ring's diameter and the shape's height: a little over the icons, as far as
        // rings.js draws.
        let pic = ((size * BLUETOOTH_PICTURE).round() as u32).clamp(8, 64);
        let cmd = format!(
            "LOOK={} PERCENT={} POPUP={} ICON_KEY={} TEXT_KEY={} LP={lp} RP={rp} CW={} ICON_W={} FACE={} SIZE={size:.1} RING_SIZE={:.1} PIC={pic} bash {} draw",
            item.look,
            u8::from(item.percent),
            u8::from(list),
            bar.icon_colour,
            bar.text_colour,
            // A Nerd Font character is 0.6 of the text size wide.
            (bar.label_size * 6.0).round() as u32,
            (size * 0.9).ceil() as u32,
            sh_quote(&format!("{}:{}", bar.font, bar.font_style)),
            size * 0.7,
            self.script("bluetooth.sh")
        );
        let geometry = if level {
            // Under the text, near the pill's bottom. The script turns it on.
            let y = (bar.pill.height / 2).saturating_sub(4);
            format!(
                " padding_left={lp} padding_right={rp} icon.padding_left=0 label.padding_right=0 \\\n  background.color=0x00000000 background.height=3 background.corner_radius=1 background.y_offset=-{y} \\\n  background.image.y_offset=-{y}"
            )
        } else {
            // As rings.js sizes a shape: 10:9, to the nearest point.
            let width = if item.look == "shape" {
                (pic * 10 + 4) / 9
            } else {
                pic
            };
            // The glyph inside the ring sits about 0.3 of its size left of centre (Nerd Font
            // icons, measured on a real bar): moved right by that, the item keeps its width.
            let shift = if item.look == "ring" {
                (size * 0.7 * 0.3).round() as i32
            } else {
                0
            };
            format!(
                " padding_left={lp} padding_right={rp} icon.width={width} icon.align=center icon.padding_left={shift} \\\n  icon.padding_right={} icon.background.height={pic} label.padding_left=4 label.padding_right=0",
                -shift
            )
        };
        let (popup, events) = if list {
            (
                format!(
                    "{}{}",
                    click_script(&format!("sketchybar --set {name} popup.drawing=toggle")),
                    self.popup_look(side)
                ),
                "system_woke mouse.exited.global",
            )
        } else {
            (String::new(), "system_woke")
        };
        let main = format!(
            "{add} drawing=off label=\"--\" update_freq={} \\\n  script={}{tail}{popup}{geometry} \\\n  --subscribe {name} {events}",
            item.every(),
            sh_quote(&cmd)
        );
        self.line(main);
        self.members.push(name.clone());
        self.last_added = Some(name.clone());
        if list {
            self.bluetooth_list(name);
        }
    }

    /// The popup in the theme's colours and the pill's shape.
    fn popup_look(&self, side: &str) -> String {
        let p = &self.bar.pill;
        let own = self
            .bar
            .pills
            .iter()
            .find(|pill| pill.items.iter().any(|i| i.is(KindId::Bluetooth)))
            .map(|pill| pill.colour.as_str())
            .filter(|c| !c.is_empty() && *c != "none");
        format!(
            " \\\n  popup.align={side} popup.height=28 popup.background.color={} popup.background.corner_radius={} \\\n  popup.background.border_width={} popup.background.border_color=$C_{}",
            // Nearly solid, whatever the pills are: it lies over windows.
            argb(own.unwrap_or(&p.colour), 94),
            p.corner_radius,
            p.border_width,
            p.border_colour
        )
    }

    /// The list's items, added once: the script fills the device rows (items can't be added
    /// later without a flicker) and hides the spare ones. Each row is a slider, the one item
    /// that holds a name, a level bar and a number side by side on one line of a popup.
    fn bluetooth_list(&mut self, name: &str) {
        let bar = self.bar;
        let text = &bar.text_colour;
        // Fixed widths line the bars up: the glyph, two spaces and 20 characters of name; a bolt,
        // a space and "100%".
        let name_width = (23.0 * bar.icon_size * 0.6).ceil() as u32 + 12;
        let number_width = (6.0 * bar.label_size * 0.6).ceil() as u32 + 18;
        let slots = (1..=BLUETOOTH_ROWS)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        self.line(format!("for slot in {slots}; do"));
        self.line(format!(
            "  sketchybar --add slider {name}.row.$slot popup.{name} 56 --set {name}.row.$slot drawing=off icon.color=$C_{text} \\\n    icon.width={name_width} icon.padding_left=8 icon.padding_right=4 slider.background.height=5 slider.background.corner_radius=3 \\\n    slider.knob.drawing=off label.width={number_width} label.align=right label.padding_left=10 label.padding_right=8"
        ));
        self.line("done");
        let open = format!("{BLUETOOTH_SETTINGS}; sketchybar --set {name} popup.drawing=off");
        self.line(format!(
            "sketchybar --add item {name}.settings popup.{name} --set {name}.settings icon={} icon.color=$C_{} \\\n  icon.padding_left=8 icon.padding_right=8 label={} label.color=$C_{text} label.padding_right=8{}",
            sh_quote("\u{f0493}"),
            bar.icon_colour,
            sh_quote("Bluetooth settings…"),
            click_script(&open)
        ));
    }

    fn link(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        let Item { icon, label, .. } = s.item;
        let icon = if icon.is_empty() {
            glyph(KindId::Link)
        } else {
            icon
        };
        let hidden = if label.is_empty() {
            " label.drawing=off"
        } else {
            ""
        };
        self.line(format!(
            "{add} icon={} icon.color=$C_{} label={}{hidden}{tail}",
            sh_quote(icon),
            self.bar.icon_colour,
            sh_quote(label)
        ));
    }

    fn own_script(&mut self, s: &Slot<'a>) {
        let Slot { add, tail, .. } = s;
        let Item { icon, label, .. } = s.item;
        let label = if label.is_empty() { "--" } else { label };
        let cmd = format!("bash {}", sh_quote(&s.item.path));
        self.line(format!(
            "{add} icon={} icon.color=$C_{} label={} update_freq={} \\\n  script={}{tail}",
            sh_quote(icon),
            self.bar.icon_colour,
            sh_quote(label),
            s.item.every(),
            sh_quote(&cmd)
        ));
    }

    /// One script updates every stat.
    fn stats_dispatcher(&mut self) {
        let bar = self.bar;
        if let Some(side) = self.stats_side {
            let names: Vec<&str> = self.stats.iter().map(|(s, _)| s.as_str()).collect();
            let disk_at = self
                .stats
                .iter()
                .find(|(s, _)| *s == KindId::Disk)
                .map_or(80, |(_, d)| *d);
            let cmd = format!(
                "STATS=\"{}\" DISK_AT={disk_at} EVERY={} GPU={} ICON_KEY={} bash {}",
                names.join(" "),
                bar.stats_every,
                self.gpu_mode,
                bar.icon_colour,
                self.script("stats.sh")
            );
            self.line("");
            self.line("# One script updates all the stats.");
            self.line(format!(
                "sketchybar --add item stats_dispatcher {side} --set stats_dispatcher drawing=off update_freq={} script={}",
                bar.stats_every,
                sh_quote(&cmd)
            ));
        }
    }

    /// Palette's theme item, put where its pill is; removed when the bar has none.
    fn theme_pill(&mut self) {
        let (paths, bar) = (self.paths, self.bar);
        let p = &bar.pill;
        self.line("");
        // Palette's theme item, from its own generated file (counts as wired).
        if let Some(block) = crate::wiring::palette_block(paths, "sketchybar-item") {
            self.line(block);
        }
        if let Some((side, anchor)) = &self.want_palette {
            let own = bar
                .pills
                .iter()
                .find(|p| p.items.iter().any(|i| i.is(KindId::Palette)));
            let background =
                match own.map_or_else(|| Some(argb(&p.colour, p.opacity)), |o| o.background(p)) {
                    Some(c) => format!("background.color={c}"),
                    None => "background.drawing=off".into(),
                };
            let (gap, mv) = match anchor {
                Anchor::After(prev) => (
                    p.gap,
                    format!(
                        " \\\n  --move palette_gap after {prev} --move palette after palette_gap"
                    ),
                ),
                Anchor::Before(next) => (0, format!(" \\\n  --move palette before {next}")),
                Anchor::First => (0, String::new()),
            };
            self.line(format!(
                "sketchybar --set palette_pill {background} background.corner_radius={} background.height={} \\\n  background.border_width={} background.border_color=$C_{} --set palette_gap width={gap} position={side} \\\n  --set palette position={side} icon.padding_left={e} label.padding_right={e}{mv} 2>/dev/null",
                p.corner_radius,
                p.height,
                p.border_width,
                p.border_colour,
                e = p.edge
            ));
        } else {
            self.line("sketchybar --remove palette_pill --remove palette --remove palette_gap 2>/dev/null");
        }
    }
}
