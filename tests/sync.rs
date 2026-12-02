//! Export and import between Macs.

mod common;

use std::fs;

use common::Home;

/// One Mac: a theme, a wallpaper, settings, configs, wired.
fn source_mac() -> Home {
    let home = Home::new();
    home.write(".tmux.conf", "set -g mouse on\n");
    home.write(".aerospace.toml", "gaps = 8\n");
    home.write(
        ".config/sketchybar/sketchybarrc",
        "#!/bin/bash\nPILL=0xf0292e42\n",
    );
    home.write(".config/sketchybar/plugins/clock.sh", "date\n");
    home.write(".config/sketchybar/.DS_Store", "finder");
    home.write(".config/sketchybar/sketchybarrc.bak-habits", "old");
    home.write(".config/sketchybar/plugins/clock.sh.bak", "old");
    home.write(".zshrc", "export SECRET=hunter2\n");
    let img = home.write("pic.png", "png");
    home.ok(&["set", "nord"]);
    home.ok(&["bg", "add", "--theme", "nord", img.to_str().unwrap()]);
    home.ok(&["apps", "off", "btop"]);
    home.ok(&["init"]);
    home
}

#[test]
fn export_takes_palette_and_configs_but_not_shell_rc() {
    let mac = source_mac();
    let out_dir = mac.path("Export");
    let out = mac.ok(&["export", out_dir.to_str().unwrap()]);
    assert!(
        out.contains("Created") && out.contains("sync.toml"),
        "{out}"
    );

    let exported = |rel: &str| out_dir.join(rel);
    assert!(exported("palette-export.toml").is_file());
    assert!(exported("README.txt").is_file());
    assert!(exported("palette/settings.toml").is_file());
    assert!(exported("palette/themes/nord/backgrounds/pic.png").is_file());
    assert!(exported("configs/.tmux.conf").is_file());
    assert!(exported("configs/.aerospace.toml").is_file());
    assert!(exported("configs/.config/sketchybar/plugins/clock.sh").is_file());
    assert!(
        !exported("configs/.zshrc").exists(),
        "shell rc files hold secrets"
    );
    // Finder files and backups stay on this Mac.
    assert!(!exported("configs/.config/sketchybar/.DS_Store").exists());
    assert!(!exported("configs/.config/sketchybar/sketchybarrc.bak-habits").exists());
    assert!(!exported("configs/.config/sketchybar/plugins/clock.sh.bak").exists());
    // Rebuilt on any Mac, so not exported.
    assert!(!exported("palette/generations").exists());
    assert!(!exported("palette/backup").exists());

    let sync = mac.read(".config/palette/sync.toml");
    assert!(
        sync.contains("\".aerospace.toml\"") && sync.contains("# \".zshrc\""),
        "{sync}"
    );

    // Without wallpapers.
    let out_dir2 = mac.path("Export2");
    mac.ok(&["export", out_dir2.to_str().unwrap(), "--no-wallpapers"]);
    assert!(!out_dir2.join("palette/themes/nord/backgrounds").exists());

    // The wallpaper library: off by default, on with --library or sync.toml.
    mac.write(".config/palette/wallpapers/trips/lake.png", "png");
    assert!(sync.contains("library = false"), "{sync}");
    let off = mac.path("ExportOff");
    mac.ok(&["export", off.to_str().unwrap()]);
    assert!(!off.join("palette/wallpapers").exists(), "off by default");
    let out_dir3 = mac.path("Export3");
    mac.ok(&["export", out_dir3.to_str().unwrap(), "--library"]);
    assert!(out_dir3.join("palette/wallpapers/trips/lake.png").is_file());
    mac.write(
        ".config/palette/sync.toml",
        &sync.replace("library = false", "library = true"),
    );
    let out_dir4 = mac.path("Export4");
    mac.ok(&["export", out_dir4.to_str().unwrap()]);
    assert!(out_dir4.join("palette/wallpapers/trips/lake.png").is_file());
    let out_dir5 = mac.path("Export5");
    mac.ok(&["export", out_dir5.to_str().unwrap(), "--no-library"]);
    assert!(!out_dir5.join("palette/wallpapers").exists());

    // An unrelated non-empty folder is refused; an earlier export is refreshed.
    mac.write("Busy/file.txt", "x");
    assert!(
        mac.fails(&["export", mac.path("Busy").to_str().unwrap()])
            .contains("isn't empty")
    );
    mac.ok(&["export", out_dir.to_str().unwrap()]);
}

#[test]
fn import_sets_up_another_mac() {
    let old = source_mac();
    let out_dir = old.path("Export");
    old.ok(&["export", out_dir.to_str().unwrap()]);

    let new = Home::new();
    new.write(".tmux.conf", "set -g status off\n");
    let dir = out_dir.to_str().unwrap();

    let dry = new.ok(&["import", dir, "--dry-run"]);
    assert!(
        dry.contains("Dry run") && dry.contains("replace  ~/.tmux.conf"),
        "{dry}"
    );
    assert_eq!(new.read(".tmux.conf"), "set -g status off\n");

    let out = new.ok(&["import", dir]);
    assert!(out.contains("backed up to"), "{out}");
    assert!(out.contains("Theme: nord"), "{out}");
    assert_eq!(new.ok(&["current"]).trim(), "nord");
    assert_eq!(new.read(".aerospace.toml"), "gaps = 8\n");
    assert!(
        new.palette_dir()
            .join("themes/nord/backgrounds/pic.png")
            .is_file()
    );
    assert!(
        new.read(".config/palette/settings.toml")
            .contains("btop = false")
    );

    // The old Mac's home folder became this one's in the import lines.
    let tmux = new.read(".tmux.conf");
    let old_home = old.dir.path().to_string_lossy().to_string();
    let new_home = new.dir.path().to_string_lossy().to_string();
    assert!(
        !tmux.contains(&old_home) && tmux.contains(&new_home),
        "{tmux}"
    );
    assert!(new.ok(&["init"]).contains("already wired"));

    // The replaced original is in the backup.
    let backups: Vec<_> = fs::read_dir(new.palette_dir().join("backup"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert!(backups.iter().any(|b| {
        fs::read_to_string(b.join(".tmux.conf")).is_ok_and(|t| t == "set -g status off\n")
    }));
}

#[test]
fn import_refuses_what_isnt_an_export() {
    let home = Home::new();
    home.write("Random/x.txt", "x");
    assert!(
        home.fails(&["import", home.path("Random").to_str().unwrap()])
            .contains("isn't a Palette export")
    );
}
