//! Obsidian: the active pane's accent ring and fading the others (each switchable
//! with `palette obsidian`), and the snippet in every vault.

mod common;

use std::fs;

use common::Home;

const APPEARANCE: &str = "{\n  \"cssTheme\": \"Osaka Jade\",\n  \"accentColor\": \"#7ee687\",\n  \"baseFontSize\": 18\n}";
const APPEARANCE_WITH_LIST: &str =
    "{\n  \"cssTheme\": \"Catppuccin\",\n  \"enabledCssSnippets\": [\n    \"wide\"\n  ]\n}";

/// Two vaults registered the way Obsidian does it.
fn vaults(home: &Home) {
    let a = home.path("Notes/Observatory");
    let b = home.path("Notes/Grail");
    home.write("Notes/Observatory/.obsidian/appearance.json", APPEARANCE);
    home.write(
        "Notes/Grail/.obsidian/appearance.json",
        APPEARANCE_WITH_LIST,
    );
    home.write(
        "Library/Application Support/obsidian/obsidian.json",
        &format!(
            "{{\"vaults\":{{\"1\":{{\"path\":\"{}\",\"ts\":1,\"open\":true}},\"2\":{{\"path\":\"{}\",\"ts\":2}}}}}}",
            a.display(),
            b.display()
        ),
    );
}

#[test]
fn obsidian_snippet_in_every_vault() {
    let home = Home::new();
    vaults(&home);
    home.ok(&["set", "tokyo-night"]);
    let out = home.ok(&["init"]);
    assert!(
        out.contains("snippet written to 2 vault(s) and switched on"),
        "{out}"
    );

    for vault in ["Observatory", "Grail"] {
        let css = home.read(&format!("Notes/{vault}/.obsidian/snippets/palette.css"));
        assert!(css.starts_with("/* Palette: tokyo-night"), "{css}");
        assert!(css.contains("--background-primary: #1a1b26 !important;"));
        assert!(css.contains("--accent-h: 221 !important;"));
        // Heading colours on the headings themselves, and Catppuccin's palette.
        assert!(css.contains(".HyperMD-header-1"), "{css}");
        assert!(css.contains("--ctp-base: 26, 27, 38 !important;"), "{css}");
        let appearance = home.read(&format!("Notes/{vault}/.obsidian/appearance.json"));
        assert!(appearance.contains("\"palette\""), "{appearance}");
    }
    assert!(
        home.read("Notes/Grail/.obsidian/appearance.json")
            .contains("[\"wide\", \"palette\"]")
    );

    // Each vault's own list comes back exactly; the snippet file goes.
    home.ok(&["init", "--remove"]);
    assert_eq!(
        home.read("Notes/Observatory/.obsidian/appearance.json"),
        APPEARANCE
    );
    assert_eq!(
        home.read("Notes/Grail/.obsidian/appearance.json"),
        APPEARANCE_WITH_LIST
    );
    assert!(
        !home
            .path("Notes/Grail/.obsidian/snippets/palette.css")
            .exists()
    );
}

#[test]
fn obsidian_never_overwrites_a_users_own_snippet() {
    let home = Home::new();
    vaults(&home);
    home.write("Notes/Grail/.obsidian/snippets/palette.css", "/* mine */\n");
    home.ok(&["set", "tokyo-night"]);
    let out = home.ok(&["init"]);
    assert!(out.contains("is your own snippet"), "{out}");
    assert_eq!(
        home.read("Notes/Grail/.obsidian/snippets/palette.css"),
        "/* mine */\n"
    );
    assert_eq!(
        home.read("Notes/Grail/.obsidian/appearance.json"),
        APPEARANCE_WITH_LIST
    );
}

const RING: &str = ".workspace-leaf.mod-active::after";
const DIM: &str = ".workspace-leaf:not(.mod-active) > .workspace-leaf-content { opacity";

#[test]
fn ring_and_dim_follow_the_setting() {
    let home = Home::new();
    home.ok(&["set", "nord"]);
    let css = home.current_file("obsidian.css");
    assert!(
        css.contains(RING) && css.contains(DIM),
        "both on by default"
    );
    assert!(
        css.contains("border: 2px solid #81a1c1"),
        "ring in nord's accent"
    );
    // Only for a split editor: every rule is scoped to a root with two panes.
    for line in css.lines().filter(|l| l.contains(".workspace-leaf")) {
        assert!(line.starts_with(".workspace-split.mod-root:has("), "{line}");
    }

    let out = home.ok(&["obsidian", "--dim", "off"]);
    assert!(out.contains("ring on, dim the others off"), "{out}");
    let css = home.current_file("obsidian.css");
    assert!(
        css.contains(RING) && !css.contains(DIM),
        "re-rendered straight away"
    );

    home.ok(&["obsidian", "--ring", "off"]);
    let css = home.current_file("obsidian.css");
    assert!(!css.contains(RING) && !css.contains(DIM));
    assert!(
        home.read(".config/palette/settings.toml")
            .contains("[obsidian]\nfocus_ring = false\ndim_inactive = false")
    );
    // Kept across switches.
    home.ok(&["set", "tokyo-night"]);
    assert!(!home.current_file("obsidian.css").contains(RING));

    assert!(
        home.ok(&["obsidian"])
            .contains("ring off, dim the others off")
    );
    assert!(
        home.fails(&["obsidian", "--ring", "maybe"])
            .contains("use on or off")
    );
}

/// A theme set by an older build (no obsidian.css yet),
/// then Obsidian set up on its own from Settings / `palette apps on`.
#[test]
fn setting_up_a_new_app_after_an_upgrade() {
    let home = Home::new();
    vaults(&home);
    home.ok(&["set", "tokyo-night"]);
    fs::remove_file(home.palette_dir().join("current/obsidian.css")).unwrap();
    let out = home.ok(&["apps", "on", "obsidian"]);
    let dbg = home.ok(&["init", "--dry-run"]);
    assert!(out.contains("wired"), "{out}\n---\n{dbg}");
    assert!(home.palette_dir().join("current/obsidian.css").is_file());
    assert!(
        home.read("Notes/Grail/.obsidian/snippets/palette.css")
            .starts_with("/* Palette:")
    );
    // Filling in a file isn't a theme switch.
    assert!(home.fails(&["undo"]).contains("nothing to undo"));
}
