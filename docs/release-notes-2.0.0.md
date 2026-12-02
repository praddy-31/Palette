Palette 2.0.0 for Apple silicon Macs (ad-hoc signed: see the README's Install section for the first open).

**New since 1.3**
- **A rewritten Settings window:** it opens wide enough to show every page name, takes its look from the active theme, lays pages out by their own width, and keeps your place when you switch pages.
- **Battery and Bluetooth on the bar:** a Time left pill that keeps macOS's own estimate (hours left, or time to full while charging; refreshed every 2 minutes, every 10 in Performance mode). The Battery pill turns yellow in Low Power Mode. A Bluetooth item shows each connected device's battery as a level, a ring or a shape, with a list of devices on click.
- **Bar polish:** the music pill keeps one width whatever plays, and a long title slides in a loop; the workspaces' app icons take the bar's text colour; the volume icon follows the output you are using; the pill shows at once after a bar reload.
- **A shorter README** that starts with why Palette exists, with the detail moved to `docs/GUIDE.md`.

**Safer with your files**
- Every change to `settings.toml` goes through one locked, atomic write; a bad value names the file and the key, and `palette doctor` shows it.
- A broken `edits.toml` is never written over, and one bad value hides only itself.
- Your previous value is kept before Palette changes it in Konsole, KDE, GNOME Terminal and Noctalia; an unreadable file stops the change.
- Backup trimming counts only the folders Palette made, so your own backups no longer push out the newest ones.
- Temporary copies of replaced files are never readable by others, and giving a config back restores its permissions.
- Fixes in the desktop pages: Record a shortcut works again on the Windows page, one save at a time, no stray "nullnull" on the Bar page, late replies no longer paint over newer ones, and confirm buttons disarm properly.
- Bar import no longer crashes on a bracket line with no name.

**Under the hood**
- The core library, command line, app and interface code are split into smaller files, one per page or command, with many more tests.

**Install:** download `Palette-2.0.0-arm64.dmg` below, or `brew install --cask praddy-31/tap/palette`.
