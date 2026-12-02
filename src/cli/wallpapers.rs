use anyhow::{Result, bail};
use palette::theme;
use palette::{Paths, effects, state};

use super::args::{BgCommand, LibraryCommand, NewArgs, light_flag};
use super::switch::print_effects;

pub fn bg(paths: &Paths, command: BgCommand) -> Result<()> {
    match command {
        BgCommand::List => {
            let theme = palette::current(paths)?;
            let images = theme.backgrounds()?;
            if images.is_empty() {
                println!(
                    "{} has no wallpapers. Add some: palette bg add <image>…",
                    theme.name
                );
            }
            let current = effects::current_wallpaper(paths);
            let default = effects::default_wallpaper(paths, &theme);
            for image in images {
                let mark = if current.as_ref() == Some(&image) {
                    "*"
                } else {
                    " "
                };
                let def = if default.as_ref() == Some(&image) {
                    "d"
                } else {
                    " "
                };
                println!("{mark}{def} {}", image.display());
            }
        }
        BgCommand::Next | BgCommand::Prev => {
            let by = if matches!(command, BgCommand::Next) {
                1
            } else {
                -1
            };
            let theme = palette::current(paths)?;
            print_effects(&[(
                "wallpaper".into(),
                effects::step_wallpaper(paths, &theme, by)?,
            )]);
        }
        BgCommand::Again => {
            print_effects(&[("wallpaper".into(), effects::reapply_wallpaper(paths)?)]);
        }
        BgCommand::Default { name, clear, theme } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let name = if clear { None } else { name };
            effects::set_default_wallpaper(paths, &theme, name.as_deref())?;
            match name {
                Some(n) => println!("{} now starts with {n}", theme.name),
                None => println!("{} starts with its first wallpaper again", theme.name),
            }
        }
        BgCommand::Set { name, theme } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let file = effects::wallpaper_named(&theme, &name)?;
            print_effects(&[("wallpaper".into(), effects::set_wallpaper(paths, &file)?)]);
        }
        BgCommand::Remove { name, theme } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let file = effects::remove_wallpaper(&theme, &name)?;
            println!("Removed {} from {}", file.display(), theme.name);
        }
        BgCommand::Recolor {
            images,
            theme,
            engine,
            apply,
            strength,
        } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let engine = palette::studio::Engine::parse(&engine)?;
            let strength = palette::studio::Strength::parse(&strength)?;
            let mut made = Vec::new();
            for image in &images {
                println!("Recolouring {}…", image.display());
                made.push(palette::studio::recolour(&theme, image, engine, strength)?);
            }
            for file in &made {
                println!("Added {}", file.display());
            }
            if apply {
                print_effects(&[("wallpaper".into(), effects::set_wallpaper(paths, &made[0])?)]);
            }
        }
        BgCommand::Generate {
            style,
            theme,
            apply,
            seed,
        } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let file = palette::studio::generate(&theme, &style, seed)?;
            println!("Added {}", file.display());
            if apply {
                print_effects(&[("wallpaper".into(), effects::set_wallpaper(paths, &file)?)]);
            }
        }
        BgCommand::Add { images, theme } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let had_none = theme.backgrounds()?.is_empty();
            let added = effects::add_wallpapers(&theme, &images)?;
            println!(
                "Added {} wallpaper(s) to {} ({})",
                added.len(),
                theme.name,
                theme.backgrounds_dir().display()
            );
            // First wallpapers for the active theme: use one straight away.
            let is_active = state::current_theme(paths)?.as_deref() == Some(theme.name.as_str());
            if had_none && is_active {
                print_effects(&[(
                    "wallpaper".into(),
                    effects::set_wallpaper(paths, &added[0])?,
                )]);
            }
        }
        BgCommand::Library { command } => library(paths, command.unwrap_or(LibraryCommand::List))?,
        BgCommand::Get {
            url,
            folder,
            pick,
            all,
            into,
            theme,
            recolor,
        } => get_wallpapers(
            paths,
            &url,
            (folder.as_deref(), pick.as_deref(), all),
            into.as_deref(),
            theme.as_deref(),
            recolor,
        )?,
    }
    Ok(())
}

fn library(paths: &Paths, command: LibraryCommand) -> Result<()> {
    use palette::library as lib;
    match command {
        LibraryCommand::List => {
            let library = lib::list(paths)?;
            println!(
                "{} ({} picture{}, {})",
                library.dir.display(),
                library.items.len(),
                if library.items.len() == 1 { "" } else { "s" },
                lib::human_size(library.bytes)
            );
            if library.items.is_empty() {
                println!(
                    "Empty. Add pictures: palette bg library add <images…>, \
                     or palette bg get <link>"
                );
            }
            for item in &library.items {
                println!("{:>9}  {}", lib::human_size(item.bytes), item.name);
            }
        }
        LibraryCommand::Add { images, into } => {
            let added = lib::add(paths, &images, into.as_deref())?;
            for file in &added {
                println!("Added {}", file.display());
            }
        }
        LibraryCommand::Remove { name } => {
            let file = lib::remove(paths, &name)?;
            println!("Removed {}", file.display());
        }
        LibraryCommand::Use { name } => {
            print_effects(&[("wallpaper".into(), lib::use_now(paths, &name)?)]);
        }
        LibraryCommand::Theme {
            name,
            theme,
            recolor,
        } => {
            let theme = palette::theme_or_current(paths, theme.as_deref())?;
            let file = lib::add_to_theme(paths, &name, &theme, recolor)?;
            println!("Added {} to {}", file.display(), theme.name);
        }
        LibraryCommand::NewTheme {
            name,
            theme_name,
            light,
            dark,
            dry_run,
        } => {
            let mode = light_flag(light, dark);
            let drafted = lib::new_theme(paths, &name, &theme_name, mode, dry_run)?;
            if dry_run {
                print!("{}", drafted.colors_toml);
            } else {
                println!(
                    "Saved {theme_name} ({}, {}), with {name} as its wallpaper. \
                     Try it: palette set {theme_name}",
                    if drafted.light { "light" } else { "dark" },
                    drafted.mood.as_str()
                );
            }
        }
        LibraryCommand::Open => {
            let dir = lib::dir(paths);
            lib::reveal_folder(&dir)?;
            println!("Opened {}", dir.display());
        }
    }
    Ok(())
}

/// `palette bg get <url>`: list a repo's folders, or download a choice.
fn get_wallpapers(
    paths: &Paths,
    url: &str,
    (folder, pick, all): (Option<&str>, Option<&str>, bool),
    into: Option<&str>,
    theme: Option<&str>,
    recolor: bool,
) -> Result<()> {
    use palette::fetch::{self, Link};
    use palette::library::human_size;
    let theme = theme.map(|t| theme::load(paths, t)).transpose()?;
    let link = Link::parse(url)?;
    let listing = fetch::list(&link)?;
    let chosen = match link {
        Link::Image { .. } => listing.files.clone(),
        Link::GitHub { .. } => {
            let total: u64 = listing.files.iter().map(|f| f.bytes).sum();
            let folders = fetch::folders(&listing.files);
            let choosing = folder.is_some() || pick.is_some() || all;
            if !choosing || listing.files.is_empty() {
                println!(
                    "{}: {} picture{}, {} in {} folder{}",
                    link.describe(),
                    listing.files.len(),
                    if listing.files.len() == 1 { "" } else { "s" },
                    human_size(total),
                    folders.len(),
                    if folders.len() == 1 { "" } else { "s" },
                );
                for f in &folders {
                    let name = if f.path.is_empty() { "(top)" } else { &f.path };
                    println!("{:>6}  {:>9}  {name}", f.count, human_size(f.bytes));
                }
            }
            if listing.truncated {
                let example = folders
                    .iter()
                    .find(|f| !f.path.is_empty())
                    .and_then(|f| link.folder_link(f.path.split('/').next().unwrap_or("")));
                println!(
                    "\nGitHub listed only part of this repo (it's very big). Paste a folder \
                     link instead{}",
                    example.map(|e| format!(", e.g. {e}")).unwrap_or_default()
                );
            }
            if listing.files.is_empty() {
                bail!("no pictures (png, jpg, jpeg, webp, heic, tiff) there");
            }
            if !choosing {
                println!(
                    "\nDownload with --folder <path>, --pick '<pattern>' or --all \
                     (at most {} pictures / {} at a time). They go to your wallpaper library.",
                    fetch::MAX_FILES,
                    human_size(fetch::MAX_TOTAL)
                );
                return Ok(());
            }
            fetch::select(&listing.files, folder, pick, all)?
        }
    };
    println!(
        "Downloading {} picture{}…",
        chosen.len(),
        if chosen.len() == 1 { "" } else { "s" }
    );
    let done = fetch::download(paths, &link, &chosen, into)?;
    for (path, why) in &done.skipped {
        println!("skipped {path}: {why}");
    }
    println!(
        "Saved {} picture{} ({}) to {}",
        done.saved.len(),
        if done.saved.len() == 1 { "" } else { "s" },
        human_size(done.bytes),
        done.dir.display()
    );
    if let Some(theme) = theme {
        for file in &done.saved {
            let added = palette::library::copy_to_theme(file, &theme, recolor)?;
            println!("Added {} to {}", added.display(), theme.name);
        }
    }
    if done.saved.is_empty() {
        bail!("nothing was saved");
    }
    Ok(())
}

pub fn new(paths: &Paths, args: NewArgs) -> Result<()> {
    let NewArgs {
        name,
        from_wallpaper,
        light,
        dark,
        dry_run,
    } = args;
    let mode = light_flag(light, dark);
    let d = palette::studio::new_from_wallpaper(paths, &name, &from_wallpaper, mode, dry_run)?;
    println!("Picture's colours: {}", d.swatches.join(" "));
    println!(
        "{} theme, {}",
        if d.light { "light" } else { "dark" },
        d.mood.as_str()
    );
    if dry_run {
        print!("{}", d.colors_toml);
    } else {
        println!(
            "Saved {} (edit its colors.toml freely). Use it: palette set {name}",
            paths.themes().join(&name).display()
        );
    }
    Ok(())
}
