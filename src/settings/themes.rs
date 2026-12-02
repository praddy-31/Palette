use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use toml::Table;

use super::{array, flag, list, read_map, word};
use crate::favourites::{Cycle, MAX_FAVOURITES};
use crate::monochrome::Mono;
use crate::normalise::Level;

pub(super) fn read_switching(t: &Table) -> Result<(Vec<String>, Cycle, bool)> {
    Ok((
        list(t, "favourites").take(MAX_FAVOURITES).collect(),
        word(t, "next_cycles", Cycle::parse)?,
        flag(Some(t), "bar_scroll", true),
    ))
}

pub(super) fn write_switching(favourites: &[String], next: Cycle, bar_scroll: bool) -> String {
    format!(
        "# Favourite themes (`palette fav`); what `palette next` steps through: \"all\" or \"favourites\"\n\
         favourites = {}\n\
         next_cycles = \"{}\"\n\
         # Scroll on the bar's theme pill to switch theme\n\
         bar_scroll = {bar_scroll}\n",
        array(favourites),
        next.as_str(),
    )
}

pub(super) fn read_colours(t: &Table) -> Result<(Level, BTreeSet<String>, Mono)> {
    let mono = Mono::default();
    Ok((
        word(t, "readability", Level::parse)?,
        list(t, "original_colours").collect(),
        Mono {
            greys: flag(Some(t), "monochrome_greys", mono.greys),
            tint: flag(Some(t), "monochrome_tint", mono.tint),
        },
    ))
}

pub(super) fn write_colours(level: Level, original: &BTreeSet<String>, mono: Mono) -> String {
    format!(
        "# Readability fixes when a theme is used: \"off\", \"minimal\" or \"strong\"; themes left as made (`palette check`)\n\
         readability = \"{}\"\n\
         original_colours = {}\n\
         # Monochrome themes: terminal greys spaced apart; a faint tint of the theme's hue\n\
         monochrome_greys = {}\n\
         monochrome_tint = {}\n",
        level.as_str(),
        array(original),
        mono.greys,
        mono.tint,
    )
}

pub(super) fn read_glass_lift(t: &Table) -> BTreeMap<String, u8> {
    read_map(t, "glass_lift", |v| {
        Some(v.as_integer()?.clamp(0, 100) as u8)
    })
}
