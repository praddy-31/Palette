use std::collections::BTreeSet;

use toml::{Table, Value};

use super::{flag, key, quoted, section};

pub(super) fn read_off(t: &Table) -> BTreeSet<String> {
    section(t, "apps")
        .into_iter()
        .flatten()
        .filter(|(_, v)| v.as_bool() == Some(false))
        .map(|(k, _)| k.clone())
        .collect()
}

pub(super) fn write_off(off: &BTreeSet<String>) -> String {
    let lines: String = off
        .iter()
        .map(|app| format!("{} = false\n", key(app)))
        .collect();
    format!(
        "\n# Apps Palette leaves on their own look (everything else is themed)\n[apps]\n{lines}"
    )
}

pub(super) fn read_herdr(t: &Table) -> Option<String> {
    let from = section(t, "herdr")?
        .get("frost_from")
        .and_then(Value::as_str)?;
    Some(from.into())
}

pub(super) fn write_herdr(frost_from: Option<&str>) -> String {
    frost_from.map_or_else(String::new, |from| {
        format!(
            "\n# Herdr uses Palette's frosted copy of this layout (`palette glass herdr-app --frost`)\n\
             [herdr]\nfrost_from = {}\n",
            quoted(from)
        )
    })
}

pub(super) fn read_obsidian(t: &Table) -> (bool, bool) {
    let obsidian = section(t, "obsidian");
    (
        flag(obsidian, "focus_ring", true),
        flag(obsidian, "dim_inactive", true),
    )
}

pub(super) fn write_obsidian(ring: bool, dim: bool) -> String {
    format!(
        "\n# Obsidian: accent ring around the active pane, fade the others (`palette obsidian`)\n\
         [obsidian]\nfocus_ring = {ring}\ndim_inactive = {dim}\n"
    )
}
