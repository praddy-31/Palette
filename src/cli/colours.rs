use anyhow::{Context, Result, bail};
use palette::{Paths, state};

use super::args::CheckArgs;
use super::switch::print_effects;

/// The theme named, or the active one; `hint` ends the error when there is neither.
fn name_or_active(paths: &Paths, theme: Option<&str>, hint: &str) -> Result<String> {
    match theme {
        Some(t) => Ok(t.to_string()),
        None => state::current_theme(paths)?
            .with_context(|| format!("no theme is active yet: name one{hint}")),
    }
}

pub fn check(paths: &Paths, args: CheckArgs) -> Result<()> {
    let CheckArgs {
        theme,
        fix,
        level,
        original,
        app,
        glass_lift,
        greys,
        tint,
    } = args;
    if fix {
        return colours(paths, theme, Vec::new(), None, true);
    }
    palette::set_monochrome(paths, greys, tint)?;
    if let Some(lift) = glass_lift {
        let name = name_or_active(paths, theme.as_deref(), "")?;
        let lift = palette::glass::Lift::parse(&lift)?;
        let now = palette::glass::set_lift(paths, &name, Some(lift))?;
        println!("Glass lift for {name}: {}", now.label());
    }
    if app {
        apps(paths, theme.as_deref())
    } else {
        contrast(paths, theme.as_deref(), level.as_deref(), original)
    }
}

/// How the theme works in each kind of app.
fn apps(paths: &Paths, theme: Option<&str>) -> Result<()> {
    for v in palette::check::apps(paths, theme)? {
        let why = if v.why.is_empty() {
            "everything reads".to_string()
        } else {
            v.why.join("; ")
        };
        println!("{:<5} {:<34} {why}", v.grade, v.app);
    }
    let name = match theme {
        Some(t) => t.to_string(),
        None => state::current_theme(paths)?.unwrap_or_default(),
    };
    if !name.is_empty() {
        println!("\nSelections:");
        for u in palette::check::selections(paths, &name)? {
            println!("  {}  {:<26} {}", u.hex, u.what, u.apps);
        }
    }
    Ok(())
}

fn contrast(
    paths: &Paths,
    theme: Option<&str>,
    level: Option<&str>,
    original: Option<bool>,
) -> Result<()> {
    let name = name_or_active(paths, theme, " (`palette check <theme>`)")?;
    let level = level.map(palette::normalise::Level::parse).transpose()?;
    let original = original.map(|on| (name.as_str(), on));
    let (level, left) = palette::readability(paths, level, original)?;
    let r = palette::check::run(paths, Some(&name))?;
    if left.contains(&name) {
        println!(
            "{name}: original colours, no readability fixes (`--original off` to fix it again)"
        );
    } else if level == palette::normalise::Level::Off && r.fixed.is_empty() {
        println!("Readability fixes: off (`--level minimal` to turn them on)");
    } else if r.fixed.is_empty() {
        println!("Readability fixes ({}): nothing to fix", level.as_str());
    } else {
        println!(
            "Readability fixes ({}), used whenever {name} is applied:",
            level.as_str()
        );
        for ch in &r.fixed {
            println!("   {}", ch.summary());
        }
    }
    let lift = palette::glass::Lift::of(&palette::settings::load(paths)?, &name);
    for (apps, changes) in &r.glass {
        println!(
            "Glass lift ({}) in {apps} (see-through, over this wallpaper; `--glass-lift`):",
            lift.label()
        );
        for line in changes {
            println!("   {line}");
        }
    }
    for issue in &r.issues {
        println!(
            "!! {:<18} on {:<18} {:>4.1}:1  needs {}  ({})",
            issue.fg, issue.bg, issue.ratio, issue.min, issue.used_for
        );
        println!("   {} → {}", issue.fg_hex, issue.fix());
    }
    if r.issues.is_empty() {
        println!("{}", r.verdict());
        Ok(())
    } else {
        bail!("{}", r.verdict())
    }
}

pub fn colours(
    paths: &Paths,
    theme: Option<String>,
    set: Vec<String>,
    reset: Option<Option<String>>,
    fix: bool,
) -> Result<()> {
    use palette::edits::{self, Edit};
    let name = name_or_active(paths, theme.as_deref(), " (`palette colours <theme>`)")?;
    let edit = if fix {
        Some(Edit::FixContrast)
    } else if let Some(key) = reset {
        Some(Edit::Reset(key))
    } else if !set.is_empty() {
        Some(Edit::Set(palette::desktop::pairs(&set, "KEY=#RRGGBB")?))
    } else {
        None
    };
    if let Some(edit) = edit {
        let (changed, switched) = palette::edit_colours(paths, &name, &edit)?;
        if changed.is_empty() {
            println!("{name}: nothing to change");
        }
        for (key, value) in &changed {
            println!("{name}: {key} = {value}");
        }
        if let Some(s) = switched {
            print_effects(&s.effects);
        }
        return Ok(());
    }
    let sheet = edits::sheet(paths, &name)?;
    println!("{name} ({}):", sheet.mode.as_str());
    for s in &sheet.colours {
        if s.edited() {
            println!("  {:<20} {}  * yours (was {})", s.key, s.value, s.original);
        } else {
            println!("  {:<20} {}", s.key, s.value);
        }
    }
    println!("{}", sheet.report.verdict());
    if !sheet.report.issues.is_empty() {
        println!(
            "`palette colours {name} --fix` applies the suggestions (`palette check {name}` lists them)"
        );
    }
    Ok(())
}
