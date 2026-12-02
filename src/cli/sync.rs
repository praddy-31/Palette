use anyhow::{Result, bail};
use palette::doctor::{self, Status};
use palette::wiring::Step;
use palette::{Outcome, Paths, state};

use super::args::{AppsCommand, ExportArgs, ScheduleCommand, ToolsCommand};
use super::switch::{print_effects, report};

pub fn apps(paths: &Paths, command: Option<AppsCommand>) -> Result<()> {
    let (names, on) = match command {
        None => {
            for app in palette::apps(paths)? {
                let state = if app.on { "on " } else { "off" };
                println!("  {state}  {:<16} {}", app.name, app.detail);
            }
            println!("Change with `palette apps off <app>` / `palette apps on <app>`.");
            return Ok(());
        }
        Some(AppsCommand::On { apps }) => (apps, true),
        Some(AppsCommand::Off { apps }) => (apps, false),
    };
    for name in names {
        let (report, reloads) = palette::set_app(paths, &name, on)?;
        let verb = if on { "on" } else { "off" };
        println!("{name}: {verb}");
        for item in report.items.iter().filter(|i| i.step.writes()) {
            let what = if on { "wired" } else { "restored" };
            let path = item
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            println!("  {what} {path}");
        }
        if let Some(dir) = &report.backup {
            println!("  originals backed up to {}", dir.display());
        }
        print_effects(&reloads);
    }
    Ok(())
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

pub fn export(paths: &Paths, args: ExportArgs) -> Result<()> {
    let options = palette::sync::ExportOptions {
        wallpapers: args.no_wallpapers.then_some(false),
        library: (args.library || args.no_library).then_some(args.library),
        configs: args.no_configs.then_some(false),
    };
    let r = palette::sync::export(paths, &args.dir, &options)?;
    if r.created_sync {
        println!(
            "Created {} listing which of your configs to take along; edit it any time.",
            paths.root().join("sync.toml").display()
        );
    }
    println!("Exported to {}", r.dir.display());
    println!(
        "  palette   {} files, {} (themes, wallpapers, settings)",
        r.palette.files,
        mb(r.palette.bytes)
    );
    for (rel, copied) in &r.configs {
        println!("  config    ~/{rel} ({} files)", copied.files);
    }
    for rel in &r.missing {
        println!("  skipped   ~/{rel} (not on this Mac)");
    }
    println!("On the other Mac: palette import <folder> --dry-run, then without --dry-run.");
    Ok(())
}

pub fn import(paths: &Paths, dir: &std::path::Path, dry_run: bool) -> Result<()> {
    let (r, wired, effects) = palette::import(paths, dir, dry_run)?;
    let verb = if dry_run { "Would write" } else { "Wrote" };
    println!(
        "{verb} {} files ({} replace existing ones{})",
        r.written.len(),
        r.replaced.len(),
        if dry_run { ", backed up first" } else { "" }
    );
    for rel in r
        .replaced
        .iter()
        .filter(|p| !p.starts_with(".config/palette"))
        .take(40)
    {
        println!("  replace  ~/{}", rel.display());
    }
    if let Some(dir) = &r.backup {
        println!("Replaced files backed up to {}", dir.display());
    }
    if !r.relocated.is_empty() {
        println!(
            "Rewrote {} → {} in {} file(s)",
            r.old_home,
            paths.home().display(),
            r.relocated.len()
        );
    }
    let apps = palette::sync::imported_apps(&r);
    if !apps.is_empty() {
        println!("Configs for: {}", apps.join(", "));
    }
    let needs = palette::import_needs(paths, &r);
    if !needs.is_empty() {
        let names: Vec<&str> = needs.iter().map(|m| m.name).collect();
        println!("\nNot on this Mac yet: {}", names.join(", "));
        for m in needs.iter().filter(|m| m.commands.is_empty()) {
            println!(
                "  {}: not in Homebrew, get it from {}",
                m.name,
                m.site.unwrap_or("its website")
            );
        }
        let script = palette::missing::script(&needs);
        if !script.is_empty() {
            println!("To get them, copy these into a terminal (Palette runs none of them):");
            for line in script {
                println!("  {line}");
            }
        }
        println!(
            "Their configs are imported either way; each app uses its own when you install it."
        );
    }
    if dry_run {
        println!("Dry run: nothing changed.");
        return Ok(());
    }
    if let Some(theme) = &r.theme {
        println!("Theme: {theme}");
    }
    if let Some(report) = wired {
        let added = report.items.iter().filter(|i| i.step.writes()).count();
        if added > 0 {
            println!("Wired {added} more config(s) on this Mac.");
        }
    }
    print_effects(&effects);
    Ok(())
}

pub fn verify(paths: &Paths, app: Option<&str>) -> Result<()> {
    let rows = palette::verify::run(paths, app)?;
    for row in &rows {
        let (sign, text) = match &row.outcome {
            Outcome::Done(t) => ("ok ", t),
            Outcome::Failed(t) => ("!! ", t),
            Outcome::Skipped(t) | Outcome::Unchanged(t) => ("-  ", t),
        };
        println!("  {:<14} {sign} {text}", row.name);
    }
    let failed = rows.iter().filter(|r| r.failed()).count();
    if failed > 0 {
        bail!("{failed} app(s) don't show the current theme, see !! above");
    }
    println!("Every app checked shows the current theme.");
    Ok(())
}

pub fn doctor(paths: &Paths) -> Result<()> {
    let rows = doctor::run(paths)?;
    for row in &rows {
        let sign = match (row.status, row.needs_fix()) {
            (Status::Off, _) => "-  ",
            (_, true) => "!! ",
            (Status::Ok, false) => "ok ",
            (Status::Fix, false) => "!! ",
        };
        println!("  {:<14} {sign} {}", row.name, row.detail);
        for note in &row.notes {
            let mark = match (note.ok, note.info) {
                (false, _) => "!",
                (true, true) => "i",
                _ => " ",
            };
            println!("  {:<14}   {mark} {}", "", note.text);
        }
    }
    let problems = rows.iter().filter(|r| r.needs_fix()).count();
    if problems > 0 {
        bail!("{problems} thing(s) to fix, see !! above");
    }
    println!("All good.");
    Ok(())
}

pub fn init(paths: &Paths, remove: bool, dry_run: bool) -> Result<()> {
    if !remove && !dry_run && state::current_theme(paths)?.is_none() {
        bail!("set a theme first (`palette set <theme>`), so the files your configs import exist");
    }
    let (report, reloads) = palette::init(paths, remove, dry_run)?;
    if dry_run {
        println!("Dry run, no file touched:");
    }
    for item in &report.items {
        let path = item
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let what = match (&item.step, dry_run) {
            (Step::Add, true) => "would add import line".to_string(),
            (Step::Add, false) => "added import line".to_string(),
            (Step::Set, true) => "would point setting at palette".to_string(),
            (Step::Set, false) => "pointed setting at palette".to_string(),
            (Step::Restore, true) => "would restore your setting".to_string(),
            (Step::Restore, false) => "restored your setting".to_string(),
            (Step::Remove, true) => "would remove palette's lines".to_string(),
            (Step::Remove, false) => "removed palette's lines".to_string(),
            (Step::AlreadyWired, _) => "already wired".to_string(),
            (Step::NotWired, _) => "not wired".to_string(),
            (Step::NotFound, _) => "no config found, skipped".to_string(),
            (Step::Off, _) => "off (your choice), skipped".to_string(),
            (Step::Manual(why), _) => format!("do by hand: {why}"),
        };
        println!("  {:<14} {what:<30} {path}", item.target);
        if let Some(note) = &item.note {
            println!("  {:<14} {note}", "");
        }
    }
    if let Some(dir) = &report.backup {
        println!("Originals backed up to {} (last 5 kept)", dir.display());
    }
    if !reloads.is_empty() {
        println!("Apps:");
        print_effects(&reloads);
    }
    Ok(())
}

pub fn schedule(paths: &Paths, command: Option<ScheduleCommand>) -> Result<()> {
    use palette::schedule as sch;
    match command {
        None => schedule_show(paths)?,
        Some(ScheduleCommand::On {
            day,
            night,
            city,
            lat,
            lon,
            at,
            day_bar,
            night_bar,
        }) => {
            let update = sch::Update {
                day,
                night,
                city,
                lat,
                lon,
                at,
                day_bar,
                night_bar,
            };
            let result = sch::enable(paths, update)?;
            println!("Schedule on.");
            schedule_result(&result, paths);
            println!();
            schedule_show(paths)?;
        }
        Some(ScheduleCommand::Off) => {
            sch::disable(paths)?;
            println!("Schedule off. Your day and night choices are kept.");
        }
        Some(ScheduleCommand::Run) => schedule_result(&sch::apply_now(paths)?, paths),
        Some(ScheduleCommand::Cities { search }) => {
            let hits = sch::search_cities(search.as_deref().unwrap_or(""));
            if hits.is_empty() {
                println!("No city matches. Use --lat and --lon instead.");
            }
            for c in hits {
                println!(
                    "{:<20} {:<18} {:>7.2} {:>8.2}",
                    c.name, c.country, c.lat, c.lon
                );
            }
            if let Some(c) = sch::suggest_city() {
                println!("\nYour Mac's time zone suggests: {}", c.name);
            }
        }
    }
    Ok(())
}

pub fn tools(paths: &Paths, command: Option<ToolsCommand>) -> Result<()> {
    use palette::tools::{self, Starter};
    match command {
        None => {
            let status = tools::status(paths);
            if !status.homebrew {
                println!(
                    "Homebrew isn't installed. Get it from {} first (Palette never installs it).\n",
                    tools::HOMEBREW_SITE
                );
            }
            for (group, title) in [("look", "The look"), ("wallpaper", "Wallpaper recolourer")] {
                println!("{title}");
                for t in status.tools.iter().filter(|t| t.group == group) {
                    let mark = if t.installed {
                        "installed"
                    } else {
                        "not installed"
                    };
                    println!("  {} ({}): {mark}. {}", t.name, t.id, t.what);
                    for (label, commands) in [("install", &t.install), ("remove", &t.remove)] {
                        for c in commands {
                            println!("    {label}:  {c}");
                        }
                    }
                    match t.starter {
                        Starter::Available => println!(
                            "    starter: none yet. Add one with `palette tools starter {}`",
                            t.id
                        ),
                        Starter::HasConfig => {
                            println!("    starter: not offered, you already have a config")
                        }
                        Starter::Added { unchanged: true } => println!(
                            "    starter: added by Palette, unchanged. Remove with `palette tools starter {} --remove`",
                            t.id
                        ),
                        Starter::Added { unchanged: false } => {
                            println!(
                                "    starter: added by Palette, since edited by you (yours now)"
                            )
                        }
                        Starter::None => {}
                    }
                }
                println!();
            }
            println!("Run the commands above in a terminal yourself: Palette never runs Homebrew.");
        }
        Some(ToolsCommand::Starter { tool, remove: true }) => {
            let trashed = tools::remove_starter(paths, &tool)?;
            println!(
                "Moved the {tool} starter config to the Trash ({})",
                trashed.display()
            );
        }
        Some(ToolsCommand::Starter {
            tool,
            remove: false,
        }) => {
            let added = tools::add_starter(paths, &tool)?;
            println!("Added the {tool} starter config:");
            for f in &added.files {
                println!("  {}", f.display());
            }
            if let Some(report) = &added.wiring {
                for item in report.items.iter().filter(|i| i.step.writes()) {
                    println!("  {:<16} wired to Palette's colours", item.target);
                }
            }
            print_effects(&added.effects);
            if !added.hint.is_empty() {
                println!("{}.", added.hint);
            }
        }
    }
    Ok(())
}

fn schedule_result(result: &palette::schedule::Applied, paths: &Paths) {
    use palette::schedule::Applied;
    match result {
        Applied::Off => println!("The schedule is off."),
        Applied::Unchanged { phase, theme } => {
            println!(
                "Nothing to do: {theme} is already right for the {}.",
                phase.as_str()
            )
        }
        Applied::KeptManual { wanted, active, .. } => {
            println!("Left {active} alone (you chose it); {wanted} comes back at the next change.")
        }
        Applied::Switched { phase, switch } => {
            println!("It is {}: switching.", phase.as_str());
            report(switch, paths);
        }
    }
}

fn schedule_show(paths: &Paths) -> Result<()> {
    use palette::schedule::{Mode, Phase};
    let st = palette::schedule::which_now(paths)?;
    let s = &st.schedule;
    println!("Schedule: {}", if s.on { "on" } else { "off" });
    println!(
        "  day theme    {}",
        if s.day.is_empty() {
            "(not set)"
        } else {
            &s.day
        }
    );
    println!(
        "  night theme  {}",
        if s.night.is_empty() {
            "(not set)"
        } else {
            &s.night
        }
    );
    if !s.day_bar.is_empty() || !s.night_bar.is_empty() {
        let or = |b: &str| {
            if b.is_empty() {
                "(stays)".to_string()
            } else {
                b.to_string()
            }
        };
        println!("  day bar      {}", or(&s.day_bar));
        println!("  night bar    {}", or(&s.night_bar));
    }
    match s.mode {
        Mode::Fixed => println!(
            "  fixed times  day {}, night {}",
            palette::schedule::fmt_hm(s.day_at),
            palette::schedule::fmt_hm(s.night_at)
        ),
        Mode::Sun => println!(
            "  sun at       {}",
            st.place
                .as_deref()
                .unwrap_or("(no place set: --city or --lat/--lon)")
        ),
    }
    if let Some(p) = &st.problem {
        println!("  note         {p}");
        if s.mode == Mode::Sun
            && let Some(c) = palette::schedule::suggest_city()
        {
            println!("  suggestion   {} (from your time zone)", c.name);
        }
        return Ok(());
    }
    let Some(now) = &st.now else { return Ok(()) };
    match (now.polar, now.day_starts, now.night_starts) {
        (Some(Phase::Day), ..) => println!("  today        polar day: the sun doesn't set"),
        (Some(Phase::Night), ..) => println!("  today        polar night: the sun doesn't rise"),
        (None, Some(d), Some(n)) => println!(
            "  today        {} {}, {} {}",
            if s.mode == Mode::Sun {
                "sunrise"
            } else {
                "day from"
            },
            st.hm(d),
            if s.mode == Mode::Sun {
                "sunset"
            } else {
                "night from"
            },
            st.hm(n)
        ),
        _ => {}
    }
    println!("  right now    {}", now.phase.as_str());
    match now.next {
        Some((t, to)) => println!(
            "  next change  {} {} -> {}",
            st.hm(t),
            st.day_word(t),
            s.theme_for(to)
        ),
        None => println!("  next change  none within a year"),
    }
    Ok(())
}

pub fn catch_up(paths: &Paths, app: &str) -> Result<()> {
    let names: Vec<_> = palette::TOLD_WHILE_RUNNING
        .iter()
        .map(|(a, _)| *a)
        .collect();
    if !names.contains(&app) {
        bail!("only these apps need it: {}", names.join(", "));
    }
    match palette::catch_up(paths, app, 1, std::time::Duration::ZERO) {
        None => {
            println!("{app} already shows the current theme (or Palette doesn't theme it)")
        }
        Some(Outcome::Done(note)) => println!("{app}: {note}"),
        Some(Outcome::Skipped(why) | Outcome::Unchanged(why)) => println!("{app}: {why}"),
        Some(Outcome::Failed(e)) => bail!("{app}: {e}"),
    }
    Ok(())
}

pub fn imported(paths: &Paths, action: Option<&str>, app: Option<String>) -> Result<()> {
    match (action, app) {
        (None, _) => {
            let list = palette::arrived(paths);
            if list.is_empty() {
                println!("No app from an import is waiting to be set up.");
            }
            for a in list {
                let state = match a.state {
                    palette::missing::Waiting::Ask => "installed, not set up yet",
                    palette::missing::Waiting::Later => "installed, you said not now",
                };
                println!("{:<12} {state}: `palette imported use {}`", a.name, a.id);
                if let Some(start) = a.start {
                    println!("{:<12} then start it yourself: {start}", "");
                }
            }
        }
        (Some(action), Some(app)) => {
            let app = app.to_ascii_lowercase();
            if !palette::arrived(paths).iter().any(|a| a.id == app) {
                bail!("{app} isn't waiting (see `palette imported`)");
            }
            if action == "use" {
                let effects = palette::use_arrived(paths, &app)?;
                println!("{app} now uses the imported config with Palette's colours.");
                print_effects(&effects);
            } else {
                palette::later_arrived(paths, &app)?;
                println!("{app}: not now. `palette imported use {app}` any time.");
            }
        }
        (Some(_), None) => bail!("name the app: `palette imported use sketchybar`"),
    }
    Ok(())
}
