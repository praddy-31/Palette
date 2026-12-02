//! What a pill can hold: the library of items.

use serde::Serialize;

/// Which item a pill holds, in [`KINDS`]' order. `Item::kind` keeps the text, so a bar file with
/// an unknown kind still loads; [`find_kind`] is where text becomes a `KindId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KindId {
    Workspaces,
    FrontApp,
    Palette,
    Clock,
    Battery,
    BatteryTime,
    Volume,
    Bluetooth,
    Brightness,
    Weather,
    Habits,
    Dispatch,
    Nowplaying,
    Cpu,
    Gpu,
    Temp,
    Gputemp,
    Pwr,
    Mem,
    Disk,
    Vpn,
    Net,
    Link,
    Script,
}

impl KindId {
    /// Its name in `bar.toml`, in the app and on SketchyBar.
    pub const fn as_str(self) -> &'static str {
        match self {
            KindId::Workspaces => "workspaces",
            KindId::FrontApp => "front_app",
            KindId::Palette => "palette",
            KindId::Clock => "clock",
            KindId::Battery => "battery",
            KindId::BatteryTime => "battery_time",
            KindId::Volume => "volume",
            KindId::Bluetooth => "bluetooth",
            KindId::Brightness => "brightness",
            KindId::Weather => "weather",
            KindId::Habits => "habits",
            KindId::Dispatch => "dispatch",
            KindId::Nowplaying => "nowplaying",
            KindId::Cpu => "cpu",
            KindId::Gpu => "gpu",
            KindId::Temp => "temp",
            KindId::Gputemp => "gputemp",
            KindId::Pwr => "pwr",
            KindId::Mem => "mem",
            KindId::Disk => "disk",
            KindId::Vpn => "vpn",
            KindId::Net => "net",
            KindId::Link => "link",
            KindId::Script => "script",
        }
    }

    pub fn kind(self) -> &'static Kind {
        &KINDS[self as usize]
    }
}

impl Serialize for KindId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

// `KindId::kind` indexes.
const _: () = {
    let mut i = 0;
    while i < KINDS.len() {
        assert!(KINDS[i].id as usize == i);
        i += 1;
    }
};

/// Something that can go in a pill.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Kind {
    pub id: KindId,
    pub name: &'static str,
    pub what: &'static str,
    /// For grouping the "Add" menu: `desktop`, `system`, `stats`, `yours`.
    pub group: &'static str,
    /// Only one in the bar.
    pub single: bool,
    /// What a click opens, unless you change it.
    pub click: &'static str,
    /// Refresh, in seconds (0: updates on events, or never).
    pub every: u32,
    /// Uses the network (shown in the app).
    pub network: bool,
}

const OPEN_AM: &str = "open -a 'Activity Monitor'";
const fn kind(
    id: KindId,
    name: &'static str,
    what: &'static str,
    group: &'static str,
    click: &'static str,
    every: u32,
) -> Kind {
    Kind {
        id,
        name,
        what,
        group,
        single: true,
        click,
        every,
        network: false,
    }
}

pub const KINDS: &[Kind] = &[
    kind(
        KindId::Workspaces,
        "Workspaces",
        "AeroSpace workspaces with their apps; click to go there",
        "desktop",
        "",
        // Only a safety net: events cover every change.
        120,
    ),
    kind(
        KindId::FrontApp,
        "Active app",
        "The app you're in, icon and name",
        "desktop",
        "",
        0,
    ),
    kind(
        KindId::Palette,
        "Palette",
        "The theme: click for the picker, scroll to switch",
        "desktop",
        "",
        0,
    ),
    kind(
        KindId::Clock,
        "Clock",
        "Date and time",
        "system",
        "open -a Calendar",
        30,
    ),
    kind(
        KindId::Battery,
        "Battery",
        "Charge, and a bolt when plugged in; yellow in Low Power Mode",
        "system",
        "open 'x-apple.systempreferences:com.apple.Battery-Settings.extension'",
        120,
    ),
    kind(
        KindId::BatteryTime,
        "Time left",
        "Hours of battery left, or until it's full while charging; hidden when neither",
        "system",
        "open 'x-apple.systempreferences:com.apple.Battery-Settings.extension'",
        // macOS posts its estimate about once a minute.
        120,
    ),
    kind(
        KindId::Volume,
        "Volume",
        "Sound level, with headphones, a speaker or a screen as the icon when sound goes there",
        "system",
        "open 'x-apple.systempreferences:com.apple.Sound-Settings.extension'",
        0,
    ),
    kind(
        KindId::Bluetooth,
        "Bluetooth",
        "The connected device lowest on battery, with its level, and every device on a click; hidden when none is connected",
        "system",
        // Its own list (render.rs).
        "",
        60,
    ),
    kind(
        KindId::Brightness,
        "Brightness",
        "Screen brightness (after the first change)",
        "system",
        "open 'x-apple.systempreferences:com.apple.Displays-Settings.extension'",
        0,
    ),
    Kind {
        network: true,
        ..kind(
            KindId::Weather,
            "Weather",
            "Temperature and sky, from Open-Meteo (uses the network)",
            "system",
            "open -a Weather",
            900,
        )
    },
    kind(
        KindId::Habits,
        "Habit Tracker",
        "Today's habits done / due, and a running timer",
        "system",
        "open 'habittracker://open?view=log'",
        30,
    ),
    kind(
        KindId::Dispatch,
        "Dispatch",
        "Papers read today, or what you pick in Dispatch's Settings",
        "system",
        "open 'dispatch://open/research'",
        60,
    ),
    kind(
        KindId::Nowplaying,
        "Now playing",
        "Title and artist of what's playing, with beat lines; click: play/pause or open the player",
        "system",
        "",
        0,
    ),
    kind(KindId::Cpu, "CPU", "Processor use", "stats", OPEN_AM, 0),
    kind(KindId::Gpu, "GPU", "Graphics use", "stats", OPEN_AM, 0),
    kind(
        KindId::Temp,
        "Temperature",
        "CPU temperature (needs macmon)",
        "stats",
        OPEN_AM,
        0,
    ),
    kind(
        KindId::Gputemp,
        "GPU temperature",
        "Graphics chip temperature (needs macmon)",
        "stats",
        OPEN_AM,
        0,
    ),
    kind(
        KindId::Pwr,
        "Power",
        "Whole-Mac watts (needs macmon)",
        "stats",
        OPEN_AM,
        0,
    ),
    kind(
        KindId::Mem,
        "Memory",
        "Memory in use, like Activity Monitor",
        "stats",
        OPEN_AM,
        0,
    ),
    kind(
        KindId::Disk,
        "Disk",
        "Disk use, shown only when nearly full",
        "stats",
        "open 'x-apple.systempreferences:com.apple.settings.Storage'",
        0,
    ),
    kind(
        KindId::Vpn,
        "VPN",
        "A shield while a VPN is connected",
        "stats",
        "open 'x-apple.systempreferences:com.apple.Network-Settings.extension'",
        0,
    ),
    kind(
        KindId::Net,
        "Network",
        "Wi-Fi state and download speed",
        "stats",
        "open 'x-apple.systempreferences:com.apple.wifi-settings-extension'",
        0,
    ),
    Kind {
        single: false,
        ..kind(
            KindId::Link,
            "Link",
            "An icon or text that opens an app, a website or a folder",
            "yours",
            "",
            0,
        )
    },
    Kind {
        single: false,
        ..kind(
            KindId::Script,
            "Your script",
            "Runs a script of yours to set its icon and label",
            "yours",
            "",
            60,
        )
    },
];

pub fn find_kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id.as_str() == id)
}

/// Nerd Font glyphs.
pub(super) fn glyph(kind: KindId) -> &'static str {
    use KindId::*;
    match kind {
        Clock => "\u{f017}",
        Cpu => "\u{f2db}",
        Gpu => "\u{f108}",
        Mem => "\u{efc5}",
        Disk => "\u{f0a0}",
        Net => "\u{f019}",
        Temp => "\u{f2c9}",
        Gputemp => "\u{f2c8}",
        Pwr => "\u{f1e6}",
        Vpn => "\u{f132}",
        Link => "\u{f0c1}",
        Nowplaying => "\u{f001}",
        Workspaces | FrontApp | Palette | Battery | BatteryTime | Volume | Bluetooth
        | Brightness | Weather | Habits | Dispatch | Script => "",
    }
}
