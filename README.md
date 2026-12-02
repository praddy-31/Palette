# Palette

**Palette is a theme switcher for customised Mac desktops.** One shortcut changes the status bar, window borders, terminals, editors and wallpaper together, and your configs stay yours.

<p align="center">
  <img src="docs/media/hero.gif" width="760" alt="The quick switcher: the bar, wallpaper and light or dark mode change together">
</p>

## About

On a customised Mac, every tool keeps its colours in its own file and its own format. A new look means editing those files one by one, or settling for the themes each app comes with, which never quite match. Often it is easier to keep the old one.

Palette keeps one small file of colours for each theme and writes each app's colours from it, so a new look takes one shortcut.

## Your configs stay yours

- Most apps get a single line in their config, which loads Palette's colours. A few cannot load a file, so Palette changes the one setting that names the theme.
- Each config is backed up before the first change.
- `palette init --dry-run` shows what would change. `palette init --remove` takes the lines out and puts the settings back.

The [safety notes](docs/GUIDE.md#safety) list every case.

## Switching themes

Press ⌥⇧T, choose a theme and press Return. The menu bar icon does the same, and so does the terminal:

```sh
palette set nord
palette undo        # back to the previous theme
```

## Installation

Palette needs a Mac with Apple silicon and macOS 13 (Ventura) or later.

```sh
brew trust --cask praddy-31/tap/palette
brew install --cask praddy-31/tap/palette
```

Open Palette and follow the short tour. To install without Homebrew, see [the DMG](docs/GUIDE.md#from-the-dmg).

## Highlights

- **28 apps and parts of the desktop**, among them SketchyBar, Ghostty, kitty, tmux, Neovim, Zed, VSCodium and Obsidian ([full list](docs/GUIDE.md#what-it-themes)).
- **135 themes**: 23 come with Palette and 112 from the Omarchy community can be installed from the app.
- **Readable colours.** Palette finds text that is too faint for its background and adjusts its lightness.
- **Day and night themes**, switched at sunrise and sunset without location services.
- **Wallpapers** painted from the theme's colours, and **fonts and window glass** set per app.
- **Bar, window and border layouts** stay off until you turn them on for a tool. *Give it back* then restores your original file.

## Limits

Palette runs only on Apple silicon Macs and themes only the apps it knows. [Adding an app](docs/ADDING_A_TARGET.md) takes a small template. The network is used only for downloads you start, or for the bar's weather pill if you add it.

## Documentation

| | |
|---|---|
| [Guide](docs/GUIDE.md) | Features, settings and commands |
| [Making a theme](docs/THEME_AUTHORING.md) | Writing your own `colors.toml` |
| [Wallpapers](docs/WALLPAPERS.md) | Painting and recolouring |
| [Architecture](docs/ARCHITECTURE.md) | How Palette is built |
| [Contributing](CONTRIBUTING.md) | Building from source and sending changes |

## Acknowledgements

Palette follows the theme format of [Omarchy](https://github.com/basecamp/omarchy), a Linux distribution, and most of its colours come from there and from its community. The [credits](docs/GUIDE.md#credits) name every project Palette works with.

## Licence

[MIT](LICENSE)
