use anyhow::{Result, bail};
use palette::Paths;
use palette::settings::{Glass, TermGlass};

use super::args::{FontArgs, GlassArgs, LogState, PerformanceArgs, PerformanceState, UiArgs};

pub fn obsidian(paths: &Paths, ring: Option<bool>, dim: Option<bool>) -> Result<()> {
    let (ring, dim) = palette::obsidian_look(paths, ring, dim)?;
    let word = |on| if on { "on" } else { "off" };
    println!(
        "Obsidian active pane: ring {}, dim the others {}",
        word(ring),
        word(dim)
    );
    Ok(())
}

pub fn zed(paths: &Paths, glass: Option<Glass>, strength: Option<u8>) -> Result<()> {
    let (glass, strength) = palette::zed_look(paths, glass, strength)?;
    match glass {
        Glass::Off => println!("Zed glass: solid"),
        g => println!("Zed glass: {}, strength {strength}", g.as_str()),
    }
    Ok(())
}

pub fn glass(paths: &Paths, args: GlassArgs) -> Result<()> {
    let GlassArgs {
        app,
        kind,
        strength,
        blur,
        frost,
    } = args;
    let app = app.to_ascii_lowercase();
    if let Some(f) = frost {
        if app != "herdr-app" {
            bail!("--frost is the Herdr app's (its blur lives in a layout)");
        }
        if kind.is_some() || strength.is_some() {
            palette::glass(paths, &app, kind, strength, None)?;
        }
        println!("{}", palette::herdr_frost(paths, f)?);
        return Ok(());
    }
    let g = palette::glass(paths, &app, kind, strength, blur)?;
    match g.kind {
        TermGlass::Own => {
            println!("{app} glass: own (your {app} config decides)")
        }
        TermGlass::Solid => println!("{app} glass: solid"),
        TermGlass::Blurred => println!(
            "{app} glass: blurred, strength {}, blur {}",
            g.strength, g.blur
        ),
        k => println!("{app} glass: {}, strength {}", k.as_str(), g.strength),
    }
    Ok(())
}

pub fn font(paths: &Paths, args: FontArgs) -> Result<()> {
    let FontArgs {
        app,
        size,
        family,
        clear,
    } = args;
    let app = app.to_ascii_lowercase();
    let (size, family) = if clear {
        (Some(None), Some(None))
    } else {
        (
            size.as_deref().map(palette::font::size_arg).transpose()?,
            family.map(palette::font::family_arg),
        )
    };
    if let Some(Some(f)) = &family
        && !palette::system::fonts::families().is_empty()
        && !palette::system::fonts::families().iter().any(|x| x == f)
    {
        eprintln!(
            "note: no font family named \"{f}\" on this Mac (`palette desktop fonts` lists them)"
        );
    }
    let f = palette::font(paths, &app, size, family)?;
    let size = f.size.map_or("yours".into(), |s| format!("{s} pt"));
    let family = f.family.unwrap_or_else(|| "yours".into());
    println!("{app} font: size {size}, family {family}");
    Ok(())
}

pub fn log(paths: &Paths, state: Option<LogState>, lines: Option<usize>) -> Result<()> {
    match (state, lines) {
        (Some(LogState::Show), _) | (None, Some(_)) => {
            let tail = palette::log::tail(paths, lines.unwrap_or(20));
            if tail.is_empty() {
                println!("The log is empty (`palette log on` starts it).");
            }
            for line in tail {
                println!("{line}");
            }
        }
        (other, _) => {
            let on = palette::set_log(paths, other.map(|s| s == LogState::On))?;
            println!(
                "Log: {} ({})",
                if on { "on" } else { "off" },
                palette::log::file(paths).display()
            );
        }
    }
    Ok(())
}

pub fn performance(paths: &Paths, args: PerformanceArgs) -> Result<()> {
    let PerformanceArgs {
        state,
        glass,
        bar,
        borders,
        stats,
    } = args;
    let on = match state {
        Some(PerformanceState::On) => Some(true),
        Some(PerformanceState::Off) => Some(false),
        Some(PerformanceState::Toggle) => Some(!palette::settings::load(paths)?.performance.on),
        None => None,
    };
    let parts: Vec<(&str, bool)> = [
        ("glass", glass),
        ("bar", bar),
        ("borders", borders),
        ("stats", stats),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    let p = palette::performance(paths, on, &parts)?;
    let yes = |b: bool| if b { "on" } else { "off" };
    println!(
        "Performance mode: {} (glass {}, bar {}, borders {}, stats {})",
        yes(p.on),
        yes(p.glass),
        yes(p.bar),
        yes(p.borders),
        yes(p.stats)
    );
    Ok(())
}

pub fn ui(paths: &Paths, args: UiArgs) -> Result<()> {
    let UiArgs {
        overlay,
        windows,
        close_idle_settings,
        click,
        reopen,
        status,
    } = args;
    if windows.is_none()
        && click.is_none()
        && close_idle_settings.is_none()
        && reopen.is_none()
        && !status
    {
        palette::system::open_app(overlay).map_err(anyhow::Error::msg)?;
    } else {
        let windows = windows
            .as_deref()
            .map(palette::settings::AppWindows::parse)
            .transpose()?;
        let click = click
            .as_deref()
            .map(palette::settings::MenuClick::parse)
            .transpose()?;
        let (w, c) = palette::app_prefs(paths, windows, click)?;
        let idle = palette::set_close_idle_settings(paths, close_idle_settings)?;
        let reopen = palette::set_reopen(
            paths,
            reopen
                .as_deref()
                .map(palette::settings::Reopen::parse)
                .transpose()?,
        )?;
        println!(
            "Windows: {}\nMenu bar click: {}\nOpening again: {}\nClose idle Settings: {}",
            w.as_str(),
            c.as_str(),
            reopen.as_str(),
            if idle { "on" } else { "off" }
        );
    }
    Ok(())
}
