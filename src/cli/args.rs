use std::path::PathBuf;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, Parser, Subcommand};

const AFTER_HELP: &str = "\
Commands by job:
  Themes           list, current, set, next, prev, undo, refresh, catalog, install, update, remove, new, rename
  Picking          fav, recent, schedule, pin
  Colours          check, colours
  Wallpapers       bg
  Desktop          desktop
  Windows, fonts   glass, zed, obsidian, performance, font
  Setup, health    init, apps, doctor, verify, catch-up, tools, log
  Another Mac      export, import, imported
  App              ui, hotkey

Everything the app does is also a command here. Run `palette <command> --help` for details.";

/// Restyle your whole desktop from one palette file.
#[derive(Parser)]
#[command(
    version,
    about,
    after_help = AFTER_HELP
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// List available themes with colour swatches (* marks the active one)
    ///
    /// Words narrow the list by look: `palette list warm dark`, `palette list purple`
    /// (dark, light, warm, cool, calm, vivid, mono, soft, high-contrast, and colour names).
    #[command(display_order = 1)]
    List {
        /// Words the themes must match (by look or name)
        words: Vec<String>,
    },
    /// Print the active theme
    #[command(display_order = 2)]
    Current,
    /// Switch to a theme
    #[command(display_order = 3)]
    Set {
        name: String,
        /// Start on this one of the theme's wallpapers (name as `bg list` shows it)
        #[arg(long)]
        wallpaper: Option<String>,
        /// Show which files would change, without writing anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Switch to the next theme (alphabetical, wraps around; favourites only
    /// if `palette fav cycle favourites` is set)
    #[command(display_order = 4)]
    Next(StepArgs),
    /// Switch to the previous theme (alphabetical, wraps around)
    #[command(display_order = 5)]
    Prev(StepArgs),
    /// Go back to the previous theme (repeat to go further back)
    #[command(display_order = 6)]
    Undo,
    /// Render the active theme again (after editing starship.toml, say)
    #[command(display_order = 7)]
    Refresh,
    /// Check that every app is installed, wired and up to date
    #[command(display_order = 16)]
    Doctor,
    /// Read back what each running app actually shows (bar colours, Rex, Zed, …), pass or fail
    #[command(display_order = 16)]
    Verify {
        /// Only this app (a name from `palette apps`, or `appearance`)
        app: Option<String>,
    },
    /// Send the current theme to Orca or Rex if it holds an older one (it was closed during a
    /// switch). The Palette app does this by itself when one of them starts.
    #[command(display_order = 16, name = "catch-up")]
    CatchUp {
        /// The app's name as macOS shows it: Orca, Rex
        app: String,
    },
    /// Show or change the hotkey that opens the quick-switch overlay
    #[command(display_order = 21)]
    Hotkey {
        /// e.g. alt+shift+t, ctrl+cmd+space
        combo: Option<String>,
    },
    /// Obsidian's active pane: accent ring and fading the others
    ///
    /// Both apply when the editor is split, and are on by default. With no
    /// options this shows the current setting.
    #[command(display_order = 22)]
    Obsidian {
        /// Accent ring around the active pane
        #[arg(long, value_name = "on|off", value_parser = on_off)]
        ring: Option<bool>,
        /// Fade the other panes a little
        #[arg(long, value_name = "on|off", value_parser = on_off)]
        dim: Option<bool>,
    },
    /// Zed's window: solid or see-through glass, and how see-through
    ///
    /// Glass is blurred by default, at strength 50. With no options this shows
    /// the current setting.
    #[command(display_order = 22)]
    Zed {
        /// solid, blurred (frosted) or clear (no blur), as for `palette glass`
        #[arg(value_name = "solid|blurred|clear", value_parser = |s: &str| palette::settings::Glass::parse(s).map_err(|e| e.to_string()))]
        kind: Option<palette::settings::Glass>,
        /// The same as the word above (`--glass off` still works)
        #[arg(long, value_name = "off|blurred|clear", conflicts_with = "kind", value_parser = |s: &str| palette::settings::Glass::parse(s).map_err(|e| e.to_string()))]
        glass: Option<palette::settings::Glass>,
        /// How see-through the glass is: 0 solid, 100 fully clear
        #[arg(long, value_name = "0-100", value_parser = clap::value_parser!(u8).range(0..=100))]
        strength: Option<u8>,
    },
    /// A window (terminals, Dispatch, EasyPlots, Habit Tracker, Palette's picker and quick switcher): your own setting, solid, or see-through glass
    ///
    /// For Ghostty, kitty, Alacritty, WezTerm, Dispatch, EasyPlots and the Habit Tracker. "own" (the default) writes
    /// nothing, so the app's own config decides. Ghostty also has macOS 26's
    /// own glass (liquid-glass, liquid-clear). With only the app, this shows
    /// its current setting.
    #[command(display_order = 22)]
    Glass(GlassArgs),
    /// Apps an import brought configs for, now installed: set them up
    ///
    /// After `palette import`, apps that weren't installed are remembered. Once one is, `use`
    /// switches it on in Palette (Palette's line in the imported config, backed up first) and
    /// `later` stops the app's popup. Palette runs no installer and starts nothing: start
    /// SketchyBar or JankyBorders yourself with the `brew services start` shown.
    #[command(display_order = 31)]
    Imported {
        /// use or later (none: list them)
        #[arg(value_parser = ["use", "later"])]
        action: Option<String>,
        /// The app, e.g. sketchybar
        app: Option<String>,
    },
    /// An app's font size and family, from Palette
    ///
    /// For Ghostty, kitty, Alacritty, WezTerm (Palette's own file for each wins over your
    /// lines) and Zed, VSCodium (one key in their settings.json; your value is kept and put
    /// back with --clear). Missing = your own. With only the app, this shows the setting.
    #[command(display_order = 23)]
    Font(FontArgs),
    /// Performance mode: every glass window solid, a plainer bar and borders
    ///
    /// One switch for the GPU: Ghostty, kitty, Alacritty, WezTerm, Dispatch, EasyPlots, the
    /// Habit Tracker and Zed go solid, SketchyBar goes opaque without blur, the borders lose glow and HiDPI, and the stats pill
    /// updates every 30 s (bar and borders only when Palette manages them). Your own
    /// settings never change: `off` puts every look back. Choose the parts with --glass,
    /// --bar, --borders, --stats (on or off). With nothing, shows the current state.
    #[command(display_order = 23)]
    Performance(PerformanceArgs),
    /// A log of switches on this Mac: on, off, or show the last lines
    ///
    /// Off by default. When on, every switch, undo and refresh adds one line to
    /// ~/.config/palette/palette.log (time, app or cli, theme, what failed). It is moved
    /// to palette.log.1 at 200 KB. Nothing is ever sent anywhere.
    #[command(display_order = 24)]
    Log {
        /// on, off or show (with nothing: whether it's on, and where it is)
        state: Option<LogState>,
        /// How many lines `show` prints (20 if left out); `-n 5` alone means `show -n 5`
        #[arg(short = 'n', long)]
        lines: Option<usize>,
    },
    /// Choose which apps Palette themes (all on by default)
    #[command(display_order = 15)]
    Apps {
        #[command(subcommand)]
        command: Option<AppsCommand>,
    },
    /// Copy your Palette setup (themes, wallpapers, settings, app configs) to a folder
    #[command(display_order = 18)]
    Export(ExportArgs),
    /// Set this Mac up from an export folder (backs up whatever it replaces)
    #[command(display_order = 19)]
    Import {
        dir: PathBuf,
        /// Show what would change, without touching anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Open the Palette app's picker (or the overlay), or choose how the app behaves
    ///
    /// --windows on-demand keeps only the quick switcher loaded: the picker, Settings and
    /// the switch notice are made when opened and closed after a minute hidden, which frees
    /// their memory (the first open takes about a second). all-on-demand does the same for
    /// the quick switcher (lightest; the hotkey then takes a second after a quiet minute).
    /// --close-idle-settings on also closes Settings after ten minutes without focus while
    /// it's open. --click chooses what a click on the menu bar icon (and the bar's theme
    /// pill) opens. Each changes the setting without opening anything; --status shows them.
    #[command(display_order = 20)]
    Ui(UiArgs),
    /// Point your app configs at Palette's files (backs them up first)
    #[command(display_order = 14)]
    Init {
        /// Show what would change, without touching any file
        #[arg(long)]
        dry_run: bool,
        /// Take Palette's lines back out of your configs
        #[arg(long)]
        remove: bool,
    },
    /// Community themes you can install (Omarchy's extra themes); offline list
    #[command(display_order = 8)]
    Catalog {
        /// Words the themes must match: part of the name or title, or how they look
        /// (`palette catalog warm dark`)
        words: Vec<String>,
        /// Write every catalogue theme, drawn as made and with Palette's fixes, to one
        /// offline page (`palette catalog --sheet themes.html`)
        #[arg(long, value_name = "FILE")]
        sheet: Option<std::path::PathBuf>,
    },
    /// Install a theme from the catalogue, a GitHub link, a folder or the Rex app
    ///
    /// Takes only its colours, wallpapers and preview (never config files).
    /// `palette install rex` installs every theme that comes with Rex; one of them
    /// by its name (`palette install abyssal-trench`).
    #[command(display_order = 9)]
    Install {
        source: String,
        /// Install under this name instead
        #[arg(long)]
        name: Option<String>,
    },
    /// Download installed themes again (all of them, or the ones named)
    #[command(display_order = 10)]
    Update { names: Vec<String> },
    /// Remove a theme (one you made goes to the Trash)
    #[command(display_order = 11)]
    Remove { name: String },
    /// Make a theme from a wallpaper
    ///
    /// Colours are picked from the picture and every text colour is checked for
    /// contrast; the picture becomes the theme's wallpaper.
    #[command(display_order = 12)]
    New(NewArgs),
    /// Wallpapers of the active theme
    #[command(display_order = 13)]
    Bg {
        #[command(subcommand)]
        command: BgCommand,
    },
    /// SketchyBar, JankyBorders, AeroSpace, gowall: status and Homebrew commands
    ///
    /// Shows what is installed and the Homebrew commands to install or remove
    /// each, plus optional starter configs. Palette never runs Homebrew for you: it prints the commands to copy into
    /// a terminal. `palette tools starter <tool>` writes a small Palette-themed
    /// config, only for a tool that has no config at all (it never overwrites yours).
    #[command(display_order = 15)]
    Tools {
        #[command(subcommand)]
        command: Option<ToolsCommand>,
    },
    /// Day and night themes: show, or `on`, `off`, `run`, `cities`
    Schedule {
        #[command(subcommand)]
        command: Option<ScheduleCommand>,
    },
    /// Contrast report and readability fixes (default: the active theme)
    ///
    /// When a theme is used, Palette fixes colours that are hard to read or see (a selection
    /// the shade of the background, faint line numbers), in lightness only, never a key you
    /// edited. The report lists those fixes, then any pair still low.
    Check(CheckArgs),
    /// A theme's colours: show them, change them, or undo your changes
    ///
    /// Edits are kept in the theme's edits.toml, on top of its own colours, so
    /// `--reset` always gets the original back. The active theme re-applies.
    #[command(alias = "colors")]
    Colours {
        /// Default: the active theme
        theme: Option<String>,
        /// Change a colour, e.g. --set accent=#7aa2f7 (repeat for more)
        #[arg(long, value_name = "KEY=#RRGGBB")]
        set: Vec<String>,
        /// Undo your edits: all of them, or just KEY
        #[arg(long, value_name = "KEY", num_args = 0..=1, conflicts_with = "set")]
        reset: Option<Option<String>>,
        /// Apply every suggestion from `palette check`
        #[arg(long, conflicts_with_all = ["set", "reset"])]
        fix: bool,
    },
    /// The bar, windows and borders: SketchyBar, AeroSpace, JankyBorders
    ///
    /// `palette desktop` shows all three; `palette desktop bar` shows the bar's
    /// settings. Palette writes a tool's config only after `manage`, backing
    /// yours up first; `release` gives it back.
    Desktop {
        /// bar, windows, borders; or macos (Dock and menu bar), fonts (installed, with styles)
        tool: Option<String>,
        #[command(subcommand)]
        command: Option<DesktopCommand>,
    },
    /// Favourite themes (up to ten): `next --favourites` steps through them
    Fav {
        #[command(subcommand)]
        command: Option<FavCommand>,
    },
    /// The last themes you switched to, newest first
    Recent,
    /// Show a theme by another name (picker, bar pill, `list`); `set` takes either name.
    /// The folder keeps its name, so updates, favourites and edits keep working
    /// Keep one app on its own theme whatever you switch to (`palette pin ghostty tokyo-night`);
    /// no app: list the pins
    Pin {
        /// The app (a name from `palette apps`: ghostty, zed, sketchybar, …)
        app: Option<String>,
        /// The theme it keeps; leave out with --clear
        theme: Option<String>,
        /// Let the app follow the main theme again
        #[arg(long, conflicts_with = "theme")]
        clear: bool,
    },
    Rename {
        /// The theme (its folder name, or the name it's shown by)
        theme: String,
        /// The name to show; leave out with --clear
        name: Option<String>,
        /// Show the folder's name again
        #[arg(long, conflicts_with = "name")]
        clear: bool,
    },
}

#[derive(Subcommand)]
pub enum ScheduleCommand {
    /// Turn it on (and switch now if the other theme is due)
    On {
        /// Theme from sunrise (or the first fixed time)
        #[arg(long)]
        day: Option<String>,
        /// Theme from sunset (or the second fixed time)
        #[arg(long)]
        night: Option<String>,
        /// A city from `palette schedule cities`
        #[arg(long, conflicts_with_all = ["lat", "lon", "at"])]
        city: Option<String>,
        /// Latitude, north positive (with --lon)
        #[arg(long, allow_hyphen_values = true, conflicts_with = "at")]
        lat: Option<f64>,
        /// Longitude, east positive (with --lat)
        #[arg(long, allow_hyphen_values = true, conflicts_with = "at")]
        lon: Option<f64>,
        /// Fixed times instead of the sun: day,night, e.g. 07:00,19:00
        #[arg(long)]
        at: Option<String>,
        /// A saved bar for the day (`palette desktop bar saved`); `none` clears it
        #[arg(long)]
        day_bar: Option<String>,
        /// A saved bar for the night; `none` clears it
        #[arg(long)]
        night_bar: Option<String>,
    },
    /// Turn it off (the choices are kept)
    Off,
    /// Switch now if a sunrise/sunset has passed (for cron, launchd, Shortcuts)
    Run,
    /// List the built-in cities, or search them
    Cities { search: Option<String> },
}

#[derive(Subcommand)]
pub enum DesktopCommand {
    /// Let Palette write this tool's config (yours is backed up as the original)
    Manage,
    /// Give the config back: your original file again
    Release,
    /// Change settings, e.g. `set height=32 pill.corner_radius=10`; bar: `gpu=busy|raw`, `disk_at=80`, `width=12` (now playing: characters, 0 for the icon only), `beats=false`, `look=level|ring|shape` (Bluetooth) and `percent=false` (Bluetooth ring and shape: no number) set every item of that kind
    Set {
        #[arg(required = true, value_name = "KEY=VALUE")]
        pairs: Vec<String>,
    },
    /// Write the config again from the saved settings
    Apply,
    /// bar: as tall as the Mac's menu bar strip (the notch), pills and text to match
    Fit,
    /// The backups made before each change, newest first
    Backups,
    /// Go back to a backup: 1 is the newest, or its name (see `backups`)
    Restore {
        #[arg(default_value = "1")]
        which: String,
    },
    /// bar: the pills, numbered left to right as on screen
    Pills,
    /// bar: move a whole pill, e.g. `move habits center`, `move workspaces prev`,
    /// `move palette --before habits`
    Move {
        /// Its number from `pills`, or an item it holds (`habits`, `clock`)
        pill: String,
        /// `left`, `center` or `right` (to that side's end), or `next` / `prev`
        /// (one place right / left, into the next side at an end)
        #[arg(required_unless_present = "before", conflicts_with = "before")]
        to: Option<String>,
        /// Just before this pill instead (number or item), on its side
        #[arg(long)]
        before: Option<String>,
    },
    /// bar: the ready pills, whole layouts and looks (`add`, `look`)
    Presets,
    /// bar: add a ready pill (`add info --side left`) or switch to a whole layout (`add minimal`)
    Add {
        preset: String,
        /// For a pill: left, center or right (its end)
        #[arg(long, default_value = "right")]
        side: String,
    },
    /// bar: draw the bar in a ready look (floating, solid, minimal, notch); items stay
    Look { name: String },
    /// bar: split a pill before its item AT (1 is the second item), e.g. `split 2 3`
    Split {
        /// Its number from `pills`, or an item it holds
        pill: String,
        at: usize,
    },
    /// bar: merge a pill with the next one on its side
    Merge { pill: String },
    /// bar: a copy of a pill next to it (without items the bar holds only once)
    Duplicate { pill: String },
    /// bar: one pill's own colour, e.g. `colour habits red --opacity 80`; `bar` (the bar's
    /// pill colour) or `none` (no background)
    Colour {
        pill: String,
        colour: String,
        /// 0 to 100; `bar` for the bar's
        #[arg(long)]
        opacity: Option<String>,
    },
    /// bar: hide an item while Performance mode's "Slower bar" is on, e.g. `hide weather on`
    Hide {
        item: String,
        #[arg(value_parser = switch(), action = clap::ArgAction::Set)]
        on: bool,
    },
    /// bar: save the bar as it is under a new name (that saved bar is then in use)
    Save { name: String },
    /// bar: switch to a saved bar
    Use { name: String },
    /// bar: your icon for an app, e.g. `icon Ollama :ollama:` (a glyph of the icon font, or up
    /// to 4 characters); wins over the icon map. `--clear` gives it back to the map
    Icon {
        /// The app, as AeroSpace names it (`palette desktop bar icons` lists open ones)
        app: String,
        glyph: Option<String>,
        #[arg(long, conflicts_with = "glyph")]
        clear: bool,
    },
    /// bar: your app icons, the apps open now, and how many glyphs the icon font has
    Icons,
    /// bar: the saved bars (* = in use)
    Saved,
    /// bar: rename a saved bar
    RenameSaved { name: String, new: String },
    /// bar: delete a saved bar (the bar on screen stays)
    DeleteSaved { name: String },
    /// windows: a keyboard shortcut, e.g. `bind alt-enter exec-and-forget open -a Ghostty`
    Bind {
        key: String,
        /// The command (several: separate them with `;`)
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
        /// The binding mode
        #[arg(long, default_value = "main")]
        mode: String,
    },
    /// windows: remove a keyboard shortcut
    Unbind {
        key: String,
        #[arg(long, default_value = "main")]
        mode: String,
    },
    /// prompt: list Starship's presets, or use one (your file is backed up)
    Preset { name: Option<String> },
    /// prompt: print the prompt as Starship draws it with the saved settings
    Preview,
}

#[derive(Subcommand)]
pub enum FavCommand {
    /// List favourites and what `palette next` steps through
    List,
    /// Add a theme to your favourites
    Add { theme: String },
    /// Take a theme out of your favourites
    Remove { theme: String },
    /// What plain `palette next`/`prev` and the bar pill step through
    Cycle {
        #[arg(value_parser = ["all", "favourites"])]
        what: String,
    },
    /// Scrolling on the bar's theme pill switches theme: show, or turn it on/off
    Scroll {
        #[arg(value_parser = switch())]
        on: Option<bool>,
    },
}

#[derive(Subcommand)]
pub enum AppsCommand {
    /// Theme these apps again (wires them now)
    On {
        #[arg(required = true)]
        apps: Vec<String>,
    },
    /// Leave these apps on their own look (unwires them now, restoring their config)
    Off {
        #[arg(required = true)]
        apps: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum BgCommand {
    /// List the active theme's wallpapers (* current, d default)
    List,
    /// Switch to the active theme's next wallpaper
    Next,
    /// Switch to the active theme's previous wallpaper
    Prev,
    /// Set the current wallpaper again on every display (for a display that
    /// was unplugged during a switch; the app does this by itself)
    Again,
    /// The wallpaper a theme starts with (instead of its first)
    Default {
        /// Name as `bg list` shows it; leave out with --clear
        #[arg(required_unless_present = "clear")]
        name: Option<String>,
        /// Back to starting with the first wallpaper
        #[arg(long, conflicts_with = "name")]
        clear: bool,
        #[arg(long)]
        theme: Option<String>,
    },
    /// Use one of a theme's wallpapers now (name as `bg list` shows it)
    Set {
        name: String,
        /// Theme it belongs to (default: the active theme)
        #[arg(long)]
        theme: Option<String>,
    },
    /// Delete Palette's copy of a wallpaper (your original stays where it was)
    Remove {
        name: String,
        #[arg(long)]
        theme: Option<String>,
    },
    /// Recolour pictures to a theme's colours; the copies join its wallpapers
    Recolor {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Theme to recolour to (default: the active theme)
        #[arg(long)]
        theme: Option<String>,
        /// palette (built in) or gowall (if installed: brew install gowall)
        #[arg(long, default_value = "palette")]
        engine: String,
        /// Use the (first) recoloured picture now
        #[arg(long)]
        apply: bool,
        /// How far Palette's engine pulls towards the theme: subtle,
        /// balanced or strong (near-flat, like gowall). Not used by gowall
        #[arg(long, default_value = "balanced")]
        strength: String,
    },
    /// Paint a wallpaper from a theme's colours (gradient, mesh, waves, topo,
    /// geometric or grain)
    Generate {
        #[arg(default_value = "gradient")]
        style: String,
        #[arg(long)]
        theme: Option<String>,
        /// Use it now
        #[arg(long)]
        apply: bool,
        /// Paint variant N (saved as palette-<style>-<N>.jpg); same N, same picture
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Copy images into a theme's backgrounds folder
    Add {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Theme to add to (default: the active theme)
        #[arg(long)]
        theme: Option<String>,
    },
    /// Your wallpaper library (~/.config/palette/wallpapers): pictures for any theme
    Library {
        #[command(subcommand)]
        command: Option<LibraryCommand>,
    },
    /// Get wallpapers from a link: one picture, or a GitHub repo or folder
    /// (alone, it lists the repo's folders; then choose with --folder, --pick or --all)
    Get {
        url: String,
        /// Download everything under this folder of the repo
        #[arg(long)]
        folder: Option<String>,
        /// Download pictures whose name or path matches (`*`, `?`), e.g. '*lake*'
        #[arg(long)]
        pick: Option<String>,
        /// Download every picture (at most 200 / 2 GB at a time)
        #[arg(long)]
        all: bool,
        /// Library subfolder to save into (default: the repo's name, or `downloads`)
        #[arg(long)]
        into: Option<String>,
        /// Also add the pictures to this theme's wallpapers
        #[arg(long)]
        theme: Option<String>,
        /// With --theme: add copies recoloured to the theme
        #[arg(long, requires = "theme")]
        recolor: bool,
    },
}

#[derive(Subcommand)]
pub enum LibraryCommand {
    /// List the library's pictures, its folder and size (the default)
    List,
    /// Copy pictures into the library
    Add {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Subfolder, e.g. nord or CozyPixels/Nord
        #[arg(long)]
        into: Option<String>,
    },
    /// Delete a picture from the library (name as `bg library` shows it)
    Remove { name: String },
    /// Use a library picture as the wallpaper now (until the next theme switch)
    Use { name: String },
    /// Copy a library picture into a theme's wallpapers
    Theme {
        name: String,
        /// Theme to add to (default: the active theme)
        #[arg(long)]
        theme: Option<String>,
        /// Add a copy recoloured to the theme instead
        #[arg(long)]
        recolor: bool,
    },
    /// Make a new theme from a library picture (like `palette new --from-wallpaper`)
    NewTheme {
        name: String,
        /// The new theme's name
        theme_name: String,
        #[arg(long, conflicts_with = "dark")]
        light: bool,
        #[arg(long)]
        dark: bool,
        /// Only show the colours; save nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Open the library folder in Finder
    Open,
}

#[derive(Args)]
pub struct StepArgs {
    /// Show which files would change, without writing anything
    #[arg(long)]
    pub dry_run: bool,
    /// Step through favourites only, this time
    #[arg(long, conflicts_with = "all")]
    pub favourites: bool,
    /// Step through every theme, this time
    #[arg(long)]
    pub all: bool,
}

#[derive(Args)]
pub struct GlassArgs {
    /// ghostty, kitty, alacritty, wezterm, dispatch, easyplots or habit-tracker
    pub app: String,
    /// own, solid, blurred (frosted), clear (no blur), liquid-glass, liquid-clear
    #[arg(value_parser = |s: &str| palette::settings::TermGlass::parse(s).map_err(|e| e.to_string()))]
    pub kind: Option<palette::settings::TermGlass>,
    /// How see-through: 0 solid, 100 fully clear
    #[arg(long, value_name = "0-100", value_parser = clap::value_parser!(u8).range(0..=100))]
    pub strength: Option<u8>,
    /// How strong the blur is (blurred only; Alacritty: on or off)
    #[arg(long, value_name = "0-100", value_parser = clap::value_parser!(u8).range(0..=100))]
    pub blur: Option<u8>,
    /// herdr-app only: frost (Herdr shows a copy of your layout with its blur on; lasts
    /// across restarts; needs Herdr open to switch)
    #[arg(long, value_parser = switch())]
    pub frost: Option<bool>,
}

#[derive(Args)]
pub struct FontArgs {
    /// ghostty, kitty, alacritty, wezterm, zed or vscodium
    pub app: String,
    /// Points, halves allowed (13.5); `yours` gives it back
    #[arg(long, value_name = "N|yours")]
    pub size: Option<String>,
    /// A font family (`palette desktop fonts` lists them); `yours` gives it back
    #[arg(long, value_name = "NAME|yours")]
    pub family: Option<String>,
    /// Give both back to your own setting
    #[arg(long, conflicts_with_all = ["size", "family"])]
    pub clear: bool,
}

#[derive(Args)]
pub struct PerformanceArgs {
    /// on, off or toggle
    pub state: Option<PerformanceState>,
    /// Glass windows solid (on or off)
    #[arg(long, value_parser = on_off)]
    pub glass: Option<bool>,
    /// No blur behind the bar (on or off)
    #[arg(long, value_parser = on_off)]
    pub bar: Option<bool>,
    /// Plain window borders: no glow, hidpi off (on or off)
    #[arg(long, value_parser = on_off)]
    pub borders: Option<bool>,
    /// Stats pill every 30 s (on or off)
    #[arg(long, value_parser = on_off)]
    pub stats: Option<bool>,
}

#[derive(Args)]
pub struct ExportArgs {
    /// New or empty folder, or an earlier export to refresh
    pub dir: PathBuf,
    /// Leave wallpapers out this time
    #[arg(long)]
    pub no_wallpapers: bool,
    /// Take your wallpaper library along this time (sync.toml: `library = true` for always)
    #[arg(long, conflicts_with = "no_library")]
    pub library: bool,
    /// Leave the wallpaper library out this time
    #[arg(long)]
    pub no_library: bool,
    /// Leave your app configs out this time
    #[arg(long)]
    pub no_configs: bool,
}

#[derive(Args)]
pub struct UiArgs {
    #[arg(long)]
    pub overlay: bool,
    /// ready (all windows loaded, open at once), on-demand (lighter) or all-on-demand (lightest)
    #[arg(long, value_name = "MODE", value_parser = ["ready", "on-demand", "all-on-demand"])]
    pub windows: Option<String>,
    /// On demand: close Settings after ten minutes without focus, even while open
    #[arg(long, value_name = "ON|OFF", value_parser = switch())]
    pub close_idle_settings: Option<bool>,
    /// What a menu bar click opens: menu, picker or quick-switcher
    #[arg(long, value_name = "WHAT", value_parser = ["menu", "picker", "quick-switcher"])]
    pub click: Option<String>,
    /// What opening Palette again (Finder, Spotlight) shows while it runs
    #[arg(long, value_name = "WHAT", value_parser = ["picker", "settings", "quick-switcher"])]
    pub reopen: Option<String>,
    /// Show the settings above
    #[arg(long)]
    pub status: bool,
}

#[derive(Args)]
pub struct NewArgs {
    /// Name for the new theme (lowercase letters, digits, -)
    pub name: String,
    #[arg(long, value_name = "IMAGE")]
    pub from_wallpaper: PathBuf,
    /// Make a light theme (default: light if the picture is mostly light)
    #[arg(long, conflicts_with = "dark")]
    pub light: bool,
    /// Make a dark theme
    #[arg(long)]
    pub dark: bool,
    /// Only show the colours, save nothing
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct CheckArgs {
    pub theme: Option<String>,
    /// Apply every suggested colour (same as `palette colours --fix`)
    #[arg(long)]
    pub fix: bool,
    /// How hard the fixes push, for every theme: off, minimal (default) or strong (WCAG AA)
    #[arg(long, value_name = "LEVEL", value_parser = ["off", "minimal", "strong"])]
    pub level: Option<String>,
    /// on: use this theme exactly as its author made it (no fixes); off: fix it again
    #[arg(long, value_name = "ON|OFF", value_parser = switch())]
    pub original: Option<bool>,
    /// How the theme works in each kind of app (terminals, editors, lists, Palette)
    #[arg(long)]
    pub app: bool,
    /// Glass: how hard this theme's text is lifted on see-through windows: auto
    /// (readable over the wallpaper's average), 0 (off) or 1-100 (stronger, up to 2×)
    #[arg(long, value_name = "auto|0-100")]
    pub glass_lift: Option<String>,
    /// Monochrome themes, every one: space the grey terminal colours apart (default on)
    #[arg(long, value_name = "ON|OFF", value_parser = switch())]
    pub greys: Option<bool>,
    /// Monochrome themes, every one: a faint tint of the theme's hue (default off)
    #[arg(long, value_name = "ON|OFF", value_parser = switch())]
    pub tint: Option<bool>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum PerformanceState {
    On,
    Off,
    Toggle,
}

#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
pub enum LogState {
    On,
    Off,
    Show,
}

/// `on` or `off`, nothing else.
fn switch() -> impl TypedValueParser<Value = bool> {
    PossibleValuesParser::new(["on", "off"]).map(|v| v == "on")
}

/// `--light` or `--dark`; clap refuses both.
pub fn light_flag(light: bool, dark: bool) -> Option<bool> {
    (light || dark).then_some(light)
}

fn on_off(value: &str) -> Result<bool, String> {
    match value {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        _ => Err(format!("`{value}`: use on or off")),
    }
}

#[derive(Subcommand)]
pub enum ToolsCommand {
    /// Add (or with --remove, take away) a small Palette-themed starter config
    ///
    /// Only for a tool with no config at all; never overwrites yours. --remove
    /// moves the config to the Trash, only while it is still exactly what Palette wrote.
    Starter {
        /// sketchybar, borders or aerospace
        tool: String,
        /// Move the starter config Palette added to the Trash
        #[arg(long)]
        remove: bool,
    },
}
