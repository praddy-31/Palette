use anyhow::{Result, bail};
use palette::Paths;
use palette::desktop::{self, Applied, Tool, bar::Bar, windows::Windows};

use super::args::DesktopCommand;
use super::switch::print_effects;

pub fn desktop(paths: &Paths, tool: Option<&str>, command: Option<DesktopCommand>) -> Result<()> {
    let Some(tool) = tool else {
        // `palette desktop set …` reads `set` as the command and no tool: say which, never drop it.
        if command.is_some() {
            bail!(
                "say which first: bar, windows, borders or prompt, e.g. palette desktop bar set look=ring"
            );
        }
        overview(paths);
        return Ok(());
    };
    if tool == "fonts" || tool == "macos" {
        return desktop_mac(paths, tool, command);
    }
    let tool = Tool::parse(tool)?;
    let applied = match command {
        None => return show(paths, tool),
        Some(DesktopCommand::Backups) => return backups(paths, tool),
        Some(DesktopCommand::Restore { which }) => desktop::restore(paths, tool, &which)?,
        Some(DesktopCommand::Preset { name }) => {
            if tool != Tool::Prompt {
                bail!("presets are Starship's: palette desktop prompt preset …");
            }
            match name {
                Some(name) => desktop::prompt_preset(paths, &name)?,
                None => {
                    for p in desktop::prompt::presets() {
                        println!("{p}");
                    }
                    println!("Use one: palette desktop prompt preset <name>");
                    return Ok(());
                }
            }
        }
        Some(DesktopCommand::Preview) => return preview(paths, tool),
        Some(DesktopCommand::Bind { key, command, mode }) => change_windows(paths, tool, |w| {
            w.bind(&mode, &key, &command.join(" "));
            Ok(())
        })?,
        Some(DesktopCommand::Pills) => return pills(paths, tool),
        Some(DesktopCommand::Move { pill, to, before }) => {
            let mut bar = bar_settings(paths, tool)?;
            let from = bar.find_pill(&pill)?;
            let place = match (to, before) {
                (_, Some(b)) => desktop::bar::Place::Before(bar.find_pill(&b)?),
                (Some(to), None) => to.parse()?,
                (None, None) => unreachable!("clap requires one"),
            };
            bar.move_pill(from, place)?;
            desktop::set(paths, tool, toml::Value::try_from(&bar)?)?
        }
        Some(DesktopCommand::Presets) => return presets(paths, tool),
        Some(DesktopCommand::Add { preset, side }) => {
            let mut bar = bar_settings(paths, tool)?;
            let side = Bar::side_name(&side);
            let have = |k: &str| desktop::bar::live::have(paths, k);
            let added = desktop::bar::presets::add(&mut bar, &preset, side, &have)?;
            for s in &added.skipped {
                println!("left out {s}");
            }
            desktop::set(paths, tool, toml::Value::try_from(&bar)?)?
        }
        Some(DesktopCommand::Look { name }) => {
            let bar = bar_settings(paths, tool)?;
            let bar =
                desktop::bar::presets::with_look(&bar, &name, palette::system::menu_bar_height())?;
            desktop::set(paths, tool, toml::Value::try_from(&bar)?)?
        }
        Some(DesktopCommand::Split { pill, at }) => change_bar(paths, tool, |bar| {
            let p = bar.find_pill(&pill)?;
            bar.split_pill(p, at).map(drop)
        })?,
        Some(DesktopCommand::Merge { pill }) => change_bar(paths, tool, |bar| {
            let p = bar.find_pill(&pill)?;
            bar.merge_pill(p).map(drop)
        })?,
        Some(DesktopCommand::Duplicate { pill }) => change_bar(paths, tool, |bar| {
            let p = bar.find_pill(&pill)?;
            bar.duplicate_pill(p).map(drop)
        })?,
        Some(DesktopCommand::Colour {
            pill,
            colour,
            opacity,
        }) => change_bar(paths, tool, |bar| {
            let p = bar.find_pill(&pill)?;
            bar.set_pill_colour(p, &colour, opacity.as_deref())
        })?,
        Some(DesktopCommand::Hide { item, on }) => {
            change_bar(paths, tool, |bar| bar.hide_in_performance(&item, on))?
        }
        Some(DesktopCommand::Icon { app, glyph, clear }) => {
            icon(paths, tool, &app, glyph.as_deref(), clear)?
        }
        Some(DesktopCommand::Icons) => return icons(paths, tool),
        Some(DesktopCommand::Save { name }) => {
            bar_settings(paths, tool)?;
            let name = desktop::bar::saved::save_as(paths, &name, None)?;
            println!("saved    the bar as `{name}` (in use: changes go into it)");
            return Ok(());
        }
        Some(DesktopCommand::Use { name }) => {
            bar_settings(paths, tool)?;
            desktop::bar::saved::use_bar(paths, &name)?
        }
        Some(DesktopCommand::Saved) => return saved(paths, tool),
        Some(DesktopCommand::RenameSaved { name, new }) => {
            bar_settings(paths, tool)?;
            let new = desktop::bar::saved::rename(paths, &name, &new)?;
            println!("renamed  to `{new}`");
            return Ok(());
        }
        Some(DesktopCommand::DeleteSaved { name }) => {
            bar_settings(paths, tool)?;
            let name = desktop::bar::saved::delete(paths, &name)?;
            println!("deleted  the saved bar `{name}` (the bar on screen stays)");
            return Ok(());
        }
        Some(DesktopCommand::Unbind { key, mode }) => {
            change_windows(paths, tool, |w| w.unbind(&mode, &key))?
        }
        Some(DesktopCommand::Manage) => desktop::manage(paths, tool)?,
        Some(DesktopCommand::Release) => desktop::release(paths, tool)?,
        Some(DesktopCommand::Apply) => desktop::set(paths, tool, desktop::get(paths, tool)?)?,
        Some(DesktopCommand::Fit) if tool == Tool::Bar => desktop::fit_bar_to_menu_bar(paths)?,
        Some(DesktopCommand::Fit) => bail!("`fit` is for the bar: palette desktop bar fit"),
        Some(DesktopCommand::Set { pairs }) => {
            desktop::set_keys(paths, tool, &desktop::pairs(&pairs, "KEY=VALUE")?)?
        }
    };
    for w in &applied.warnings {
        eprintln!("note: {w}");
    }
    if let Some(b) = &applied.backup {
        println!("backup   {}", b.display());
    }
    for f in &applied.written {
        println!("wrote    {}", f.display());
    }
    print_effects(&[(tool.program().to_string(), applied.reload.clone())]);
    Ok(())
}

fn overview(paths: &Paths) {
    for tool in Tool::ALL {
        let s = desktop::status(paths, tool);
        let state = match (s.installed, s.managed) {
            (_, true) => "managed by Palette",
            (true, false) => "yours (Palette doesn't write it)",
            (false, false) => "not installed",
        };
        println!("{:<8} {:<13} {state}", tool.name(), tool.app());
    }
    println!("macos    Dock and menu bar (palette desktop macos)");
    println!("Show one: palette desktop bar | windows | borders | macos | fonts");
}

/// The settings as they are, or as Palette would start.
fn show(paths: &Paths, tool: Tool) -> Result<()> {
    let s = desktop::status(paths, tool);
    if s.managed {
        println!(
            "# Palette manages {} ({} backups kept).",
            tool.app(),
            s.backups.len()
        );
    } else {
        println!(
            "# Palette doesn't manage {} yet: these are the settings it would start from.\n# `palette desktop {} manage` backs up your config and lets Palette write it.",
            tool.app(),
            tool.name()
        );
    }
    print!("{}", toml::to_string(&desktop::get(paths, tool)?)?);
    Ok(())
}

fn backups(paths: &Paths, tool: Tool) -> Result<()> {
    let s = desktop::status(paths, tool);
    if let Some(o) = &s.original {
        println!("original  {}", o.display());
    }
    for b in &s.backups {
        println!("{}", b.display());
    }
    Ok(())
}

fn preview(paths: &Paths, tool: Tool) -> Result<()> {
    if tool != Tool::Prompt {
        bail!("only the prompt has a preview: palette desktop prompt preview");
    }
    let p: desktop::prompt::Prompt = desktop::get(paths, tool)?.try_into()?;
    let mut out = String::new();
    for s in desktop::prompt::preview(paths, &p)? {
        out.push_str(&ansi(&s));
    }
    println!("{out}\u{1b}[0m");
    Ok(())
}

fn pills(paths: &Paths, tool: Tool) -> Result<()> {
    let bar = bar_settings(paths, tool)?;
    let needs = desktop::bar::live::needs(paths);
    for (n, &i) in bar.screen_order().iter().enumerate() {
        let p = &bar.pills[i];
        let items: Vec<String> = p
            .items
            .iter()
            .map(|it| {
                let mut s = it.kind.clone();
                if it.hide_in_performance {
                    s.push_str(" (hidden in Performance mode)");
                }
                s
            })
            .collect();
        let look = match (p.colour.as_str(), p.opacity) {
            ("", None) => String::new(),
            ("none", _) => "  [no background]".into(),
            (c, o) => format!(
                "  [{}{}]",
                if c.is_empty() { "bar colour" } else { c },
                o.map(|o| format!(" {o}%")).unwrap_or_default()
            ),
        };
        println!("{:>2}  {:<7} {}{look}", n + 1, p.side, items.join(" "));
    }
    // Why an item can't work here, on lines of their own (they depend on this Mac).
    for it in bar.pills.iter().flat_map(|p| &p.items) {
        if let Some(note) = needs.get(&it.kind) {
            println!("note: {}: {note}", it.kind);
        }
    }
    println!("Move one: palette desktop bar move <number or item> left|center|right|next|prev");
    Ok(())
}

fn presets(paths: &Paths, tool: Tool) -> Result<()> {
    bar_settings(paths, tool)?;
    use desktop::bar::presets::{LOOKS, PRESETS};
    println!("Pills (palette desktop bar add <name> --side left|center|right):");
    for p in PRESETS.iter().filter(|p| p.sort == "pill") {
        println!("  {:<14} {}", p.id, p.what);
    }
    println!("Whole layouts, replacing every pill (palette desktop bar add <name>):");
    for p in PRESETS.iter().filter(|p| p.sort == "layout") {
        println!("  {:<14} {}", p.id, p.what);
    }
    println!("Looks, items stay (palette desktop bar look <name>):");
    for l in LOOKS {
        println!("  {:<14} {}", l.id, l.what);
    }
    Ok(())
}

fn icon(paths: &Paths, tool: Tool, app: &str, glyph: Option<&str>, clear: bool) -> Result<Applied> {
    bar_settings(paths, tool)?;
    if glyph.is_none() && !clear {
        bail!("give an icon (`:ollama:`) or --clear");
    }
    if let Some(g) = glyph.filter(|g| g.starts_with(':')) {
        let known = desktop::bar::glyphs(paths);
        if !known.is_empty() && !known.iter().any(|k| k == g) {
            eprintln!(
                "warning: {g} isn't in the icon font's map: the bar shows nothing for it (palette desktop bar icons)"
            );
        }
    }
    desktop::bar::set_icon(paths, app, if clear { None } else { glyph })
}

fn icons(paths: &Paths, tool: Tool) -> Result<()> {
    let bar = bar_settings(paths, tool)?;
    let glyphs = desktop::bar::glyphs(paths);
    if glyphs.is_empty() {
        println!(
            "The icon font's map isn't installed (~/.config/sketchybar/helpers/icon_map.sh): workspaces show •"
        );
    } else {
        println!(
            "{} glyphs in the icon font's map (e.g. {})",
            glyphs.len(),
            glyphs.iter().take(4).cloned().collect::<Vec<_>>().join(" ")
        );
    }
    for (app, glyph) in &bar.icons {
        println!("  {app:<24} {glyph}   (yours)");
    }
    for app in desktop::bar::open_apps(paths) {
        if !bar.icons.contains_key(&app) {
            println!("  {app:<24} -   (the map's)");
        }
    }
    Ok(())
}

fn saved(paths: &Paths, tool: Tool) -> Result<()> {
    bar_settings(paths, tool)?;
    let list = desktop::bar::saved::list(paths);
    if list.is_empty() {
        println!("No saved bars yet: palette desktop bar save <name>");
    }
    for s in list {
        println!("{} {}", if s.in_use { "*" } else { " " }, s.name);
    }
    Ok(())
}

/// A preview span as terminal colours again.
fn ansi(s: &palette::desktop::prompt::Span) -> String {
    let code = |c: &str, base: u8| -> String {
        const NAMES: [&str; 8] = [
            "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
        ];
        if let Some(hex) = c.strip_prefix('#') {
            let n = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
            format!("{};2;{};{};{}", base + 8, n(0), n(2), n(4))
        } else if let Some(i) = NAMES
            .iter()
            .position(|n| c.strip_prefix("bright_").unwrap_or(c) == *n)
        {
            let bright = if c.starts_with("bright_") { 60 } else { 0 };
            (base + bright + i as u8).to_string()
        } else {
            (base + 9).to_string()
        }
    };
    format!(
        "\u{1b}[0;{}{};{}m{}",
        if s.bold { "1;" } else { "" },
        code(&s.fg, 30),
        code(&s.bg, 40),
        s.text
    )
}

/// Change the bar's settings and apply them (a backup first, as any change).
fn change_bar(
    paths: &Paths,
    tool: Tool,
    change: impl FnOnce(&mut Bar) -> Result<()>,
) -> Result<Applied> {
    let mut bar = bar_settings(paths, tool)?;
    change(&mut bar)?;
    desktop::set(paths, tool, toml::Value::try_from(&bar)?)
}

/// The bar's saved settings, for the pill commands.
fn bar_settings(paths: &Paths, tool: Tool) -> Result<Bar> {
    if tool != Tool::Bar {
        bail!("that's one of the bar's commands: palette desktop bar …");
    }
    Ok(desktop::get(paths, tool)?.try_into()?)
}

/// Change the windows settings and apply them, for the shortcut commands.
fn change_windows(
    paths: &Paths,
    tool: Tool,
    change: impl FnOnce(&mut Windows) -> Result<()>,
) -> Result<Applied> {
    if tool != Tool::Windows {
        bail!("shortcuts are AeroSpace's: palette desktop windows bind …");
    }
    let mut w: Windows = desktop::get(paths, tool)?.try_into()?;
    change(&mut w)?;
    desktop::set(paths, tool, toml::Value::try_from(&w)?)
}

/// `palette desktop fonts [family]` and `palette desktop macos [set k=v …]`.
fn desktop_mac(paths: &Paths, what: &str, command: Option<DesktopCommand>) -> Result<()> {
    use palette::desktop::macos;
    use palette::system::fonts;
    if what == "fonts" {
        if command.is_some() {
            bail!("palette desktop fonts lists the installed fonts and their styles");
        }
        for family in fonts::families() {
            println!("{family}: {}", fonts::styles(&family).join(", "));
        }
        return Ok(());
    }
    match command {
        None => {
            print!("{}", toml::to_string(&macos::read())?);
            println!(
                "# Change: palette desktop macos set dock_autohide=true menu_bar_autohide=false"
            );
        }
        Some(DesktopCommand::Set { pairs }) => {
            print_effects(&[("macOS".to_string(), macos::set_keys(paths, &pairs)?)]);
        }
        Some(_) => bail!("palette desktop macos [set KEY=VALUE …]"),
    }
    Ok(())
}
