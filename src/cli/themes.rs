use std::path::Path;

use anyhow::Result;
use palette::Paths;

use super::switch::{colour_out, no_match, swatches};

pub fn catalog(paths: &Paths, q: &str, to: Option<&Path>) -> Result<()> {
    if let Some(file) = to {
        return sheet(paths, file);
    }
    let installed: Vec<String> = palette::install::installed(paths)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let colour = colour_out();
    let mut shown = 0;
    let rex = palette::catalog::rex_entries(paths);
    for e in palette::catalog::entries().iter().chain(&rex).filter(|e| {
        let tags = palette::search::tags(&e.colors);
        palette::search::matches(&format!("{} {}", e.name, e.title), &tags, q)
    }) {
        let mood = palette::colour::analyse(&e.theme(paths)).mood;
        let mark = if installed.contains(&e.name) {
            "*"
        } else {
            " "
        };
        println!(
            "{mark} {:<22} {:<6} {:<11} {} by {}",
            e.name,
            e.colors.mode.as_str(),
            mood.as_str(),
            if colour {
                swatches(&e.theme(paths))
            } else {
                String::new()
            },
            e.author
        );
        shown += 1;
    }
    no_match(shown, q);
    println!("\n* installed. Install one: palette install <name>");
    if !rex.is_empty() {
        println!(
            "Themes by Rex come from the Rex app on this Mac: palette install rex (all of them)"
        );
    }
    Ok(())
}

fn print_installed(done: &palette::install::Installed) {
    println!(
        "Installed {} ({} wallpaper(s), colours from {}) from {}",
        done.name, done.wallpapers, done.colours_from, done.source
    );
    if !done.filled.is_empty() {
        println!("  filled in missing colours: {}", done.filled.join(", "));
    }
}

fn sheet(paths: &Paths, file: &Path) -> Result<()> {
    let n = palette::sheet::write(paths, file)?;
    println!(
        "{n} themes in {} (open it in a browser; works offline)",
        file.display()
    );
    Ok(())
}

pub fn install(paths: &Paths, source: &str, name: Option<&str>) -> Result<()> {
    if source == "rex" && name.is_none() {
        let done = palette::install::install_rex(paths)?;
        for d in &done {
            print_installed(d);
        }
        println!(
            "{} of Rex's themes installed (the others you have already)",
            done.len()
        );
        return Ok(());
    }
    println!("Downloading…");
    let done = palette::install::install(paths, source, name)?;
    print_installed(&done);
    println!("Use it: palette set {}", done.name);
    Ok(())
}

pub fn update(paths: &Paths, names: Vec<String>) -> Result<()> {
    let names = if names.is_empty() {
        palette::install::installed(paths)
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    } else {
        names
    };
    if names.is_empty() {
        println!("No installed themes (install some: palette catalog)");
    }
    for name in names {
        match palette::install::update(paths, &name) {
            Ok(done) => print_installed(&done),
            Err(e) => println!("{name}: {e:#}"),
        }
    }
    Ok(())
}

pub fn remove(paths: &Paths, name: &str) -> Result<()> {
    let done = palette::install::remove(paths, name)?;
    if done.is_warning() {
        eprintln!("warning: {}", done.message(name));
    } else {
        println!("{}", done.message(name));
    }
    let freed = palette::unpin_theme(paths, name)?;
    if !freed.is_empty() {
        eprintln!(
            "warning: {} pinned to {name}: now following the main theme",
            freed.join(", ")
        );
    }
    Ok(())
}
