// Settings (`settings.html`): shared helpers, the `settings` object with page switching, General,
// Move and the command-line parts, and the page's wiring. Each other page adds its methods from its
// own file (settings-*.js: Apps is settings-apps.js), loaded after this one; Bar/Windows/… are in
// desktop*.js. Pure logic (keys, search, grouping, theme seeds) is in settings-logic.js, with tests.
"use strict";

// ---------------------------------------------------------------- helpers

const { armed } = SettingsLogic; // two-click confirm (settings-logic.js)

/** `1.2 GB`, `340 MB`, `12 KB` (as the CLI prints sizes). */
function size(bytes) {
  const units = ["bytes", "KB", "MB", "GB"];
  let v = bytes, u = 0;
  while (v >= 1000 && u < units.length - 1) { v /= 1000; u++; }
  return u === 0 ? `${bytes} bytes` : `${v < 10 ? v.toFixed(1) : Math.round(v)} ${units[u]}`;
}

/** An error where content should be: what happened, the last good content kept, and a Retry. */
function errorCallout(e, retry) {
  return el("div", { class: "callout danger", role: "alert" },
    el("span", { class: "ic", "data-icon": "circle-alert" }),
    el("span", { class: "grow" }, String(e)),
    retry ? el("button", { class: "btn sm", onclick: retry }, "Try again") : null);
}

/** Nothing to show: what would appear here and why it may not, and the one thing to do about it. */
function emptyState(title, body, action, onclick) {
  return el("div", { class: "empty" },
    el("div", { class: "empty-title" }, title),
    el("div", { class: "empty-body" }, body),
    action ? el("button", { class: "btn primary", onclick }, action) : null);
}

/** A check's result as an icon with a name (Setup → Check and Verify): themed, needs you, off. */
function checkMark(status) {
  const [icon, name] = { ok: ["circle-check", "OK"], fix: ["circle-alert", "Needs you"], off: ["minus", "Off"] }[status] || ["info", status];
  return el("span", { class: `s mark ${status}`, role: "img", "aria-label": name, title: name },
    el("span", { class: "ic", "data-icon": icon, "data-size": "14" }));
}

/** Placeholder rows while a page asks the core for its data (never a flash of "nothing here"). */
function skeletonRows(n = 4) {
  return el("div", { class: "skeleton-rows", "aria-busy": "true", "aria-label": "Loading" },
    ...Array.from({ length: n }, () => el("div", { class: "row skel" }, el("div", {}, el("div", { class: "skeleton line" }), el("div", { class: "skeleton line short" })))));
}

/** Theme colour keys in words. */
const LABEL = SettingsLogic.COLOUR_LABELS;

const LABELS = {
  sketchybar: ["SketchyBar", "Bar colours"],
  "sketchybar-item": ["SketchyBar theme pill", "The Palette pill in your bar"],
  borders: ["JankyBorders", "Window borders"],
  wallpaper: ["Wallpaper", "The theme's wallpaper"],
  appearance: ["Light / dark mode", "The system's appearance follows the theme"],
  gnome: ["GNOME", "Accent colour, nearest of GNOME's nine"],
  kde: ["KDE Plasma", "The whole desktop's colour scheme"],
  noctalia: ["Noctalia", "Bar, panels and launcher colours"],
  niri: ["niri", "Focus ring and window border colours"],
  foot: ["foot"],
  konsole: ["Konsole", "Its own Palette profile, made from your default"],
  "gnome-terminal": ["GNOME Terminal", "Its own Palette profile, made from your default"],
  fuzzel: ["fuzzel", "The launcher's colours"],
  ghostty: ["Ghostty"], kitty: ["kitty"], alacritty: ["Alacritty"], tmux: ["tmux"],
  wezterm: ["WezTerm", "Colours from one line before `return config` in wezterm.lua"],
  rex: ["Rex", "Imported as its theme \"palette\" on every switch (needs Remote Control on in Rex → Settings → Rex Server)"],
  herdr: ["herdr", "Follows the terminal's colours (one setting)"],
  "herdr-app": ["Herdr", "The desktop app: its own Palette theme"],
  micro: ["micro", "Its own Palette colour scheme, from micro's next start"],
  orca: ["Orca", "Its own Palette plugin, updated live: pick \"Palette Dark\" and \"Palette Light\" once in Orca's theme settings. Window glass stays Orca's own setting"],
  vscodium: ["VSCodium"], zed: ["Zed", "Its own Palette theme, opaque or glass"], neovim: ["Neovim"], btop: ["btop"],
  obsidian: ["Obsidian", "A colour snippet in every vault, on top of your theme"],
  shell: ["Shell", "Loads fzf, bat, starship, lazygit colours in new terminals"],
  starship: ["Starship"], fzf: ["fzf"], bat: ["bat"], lazygit: ["lazygit"],
  "habit-tracker": ["Habit Tracker", "Colours file the app follows (turn on in its Settings → Integrations)"],
  "chess-review": ["Chess Review", "Colours file the app follows (turn on in its Settings → Appearance)"],
  dispatch: ["Dispatch", "Colours file the app follows by itself"],
  easyplots: ["EasyPlots", "Colours file the launcher follows (its theme setting \"palette\", the default)"],
};
const appLabel = (name) => (LABELS[name] || [name])[0];

const GROUPS = [
  ["Desktop", ["sketchybar", "sketchybar-item", "borders", "gnome", "kde", "noctalia", "niri", "fuzzel", "wallpaper", "appearance"]],
  ["Terminals", ["ghostty", "kitty", "alacritty", "foot", "konsole", "gnome-terminal", "wezterm", "rex", "tmux", "herdr", "herdr-app"]],
  ["Editors", ["vscodium", "zed", "orca", "neovim", "micro", "obsidian"]],
  ["Command-line tools", ["shell", "starship", "fzf", "bat", "lazygit", "btop"]],
  ["Apps", ["habit-tracker", "chess-review", "dispatch", "easyplots"]],
];

/** What each heavy page draws every time it's shown (emptied when you leave it, see `show`). */
const DRAWN = {
  mine: ["#mine"],
  themes: ["#gt-grid", "#gt-others"],
  wallpapers: ["#wp-grid", "#lib-grid"],
};

// ---------------------------------------------------------------- settings

const settings = {
  tab: "apps",

  /** The page on screen marked in the sidebar (`colours:<theme>` marks Colours). */
  mark(tab) {
    const page = tab.split(":")[0];
    document.querySelectorAll(".nav-row").forEach((b) => {
      const on = b.dataset.tab === page;
      b.classList.toggle("is-current", on);
      if (on) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
    });
    document.querySelectorAll("[data-pane]").forEach((p) => (p.hidden = p.dataset.pane !== page));
    finder.place(page);
  },

  show(tab) {
    const page = tab.split(":")[0];
    // Leaving a heavy page: empty what it drew, so the page gives that memory back (measured:
    // My themes' drawn desktops ~45 MB, Get themes' cards ~26 MB, kept while
    // hidden). Each one is drawn again from scratch when you come back.
    const moved = this.tab.split(":")[0] !== page;
    if (moved) for (const box of DRAWN[this.tab] || []) $(box)?.replaceChildren();
    this.tab = tab;
    this.mark(tab);
    // A new page starts at its top; a redraw of the same page keeps your place.
    if (moved) $("#body").scrollTop = 0;
    if (page === "wallpapers") this.renderWallpapers();
    // Every time, not just the first: wallpapers, apps or the theme may have
    // changed in another page since the last check.
    if (page === "setup") this.check();
    if (page === "welcome") welcome.render();
    if (page === "themes") this.renderThemes();
    if (page === "mine") this.renderMine();
    if (page === "schedule") schedule.render();
    if (page === "tools") this.renderTools();
    if (page === "colours") this.renderColours(tab.split(":")[1]);
    if (["bar", "windows", "borders", "prompt"].includes(page)) desktop.render(page);
    if (page === "macos") desktop.macos();
  },

  // ---------------- import
  async importPick() {
    const box = $("#import-plan");
    try {
      const plan = await invoke("import_dialog");
      if (!plan) return;
      box.hidden = false;
      box.replaceChildren(
        el("div", {}, el("b", {}, `${plan.files} files`), ` from ${plan.dir}`),
        el("div", {}, plan.theme ? `Theme: ${plan.theme}` : "No active theme in this export"),
        plan.apps.length ? el("div", {}, `Configs for: ${plan.apps.join(", ")}`) : null,
        plan.replaced.length
          ? el("div", {}, `Replaces ${plan.replaced.length} of your files (backed up first):`, el("ul", {}, ...plan.replaced.map((p) => el("li", {}, p))))
          : el("div", { class: "note" }, "Replaces none of your files."),
        ...this.importNeeds(plan),
        el("div", { class: "actions" },
          el("button", { class: "btn primary", onclick: () => this.importApply(plan.dir) }, "Import"),
          el("button", { class: "btn", onclick: () => (box.hidden = true) }, "Cancel")));
    } catch (e) { toast(String(e), true); }
  },

  // Apps the configs need that this Mac doesn't have. Palette installs nothing: it shows
  // the brew commands to copy, as Get the tools does.
  importNeeds(plan) {
    if (!plan.missing?.length) return [];
    const script = plan.script.join("\n");
    const copy = () => invoke("copy_text", { text: script }).then(() => toast("Copied: paste into Terminal")).catch((e) => toast(String(e), true));
    return [
      el("div", { class: "import-needs" },
        el("div", {}, el("b", {}, "Not on this Mac yet: "), plan.missing.map((m) => m.name).join(", ")),
        el("div", { class: "note" }, "Their configs are imported anyway; each app uses its own once you install it. Palette edits configs and installs nothing: copy the commands into Terminal yourself."),
        ...plan.missing.filter((m) => !m.commands.length).map((m) => el("div", { class: "note" }, `${m.name}: not in Homebrew, get it from ${m.site || "its website"}.`)),
        script ? el("pre", { class: "cmd import-script" }, script) : null,
        script ? el("div", { class: "actions" },
          btnEl("Copy commands", copy),
          btnEl("Open Terminal", () => attempt(() => invoke("open_terminal")))) : null),
    ];
  },

  async importApply(dir) {
    $("#import-plan").hidden = true;
    toast("Importing…");
    await attempt(async () => { toast(await invoke("import_apply", { dir })); });
    await this.open();
  },

  /** Linux: say so, hide the Mac-only pages, show how to bind the quick switcher. */
  async applySystem() {
    if (this.system) return;
    this.system = await invoke("system_info");
    const sys = this.system;
    if (sys.version) $("#version-line").textContent = `Palette ${sys.version}`;
    if (sys.platform !== "linux") return;
    document.body.classList.add("linux"); // hides .mac-only: Get the tools, Bar, Windows, Borders, Dock & menu bar
    const line = $("#mode-line");
    line.textContent = `Linux mode · ${sys.label}`;
    line.hidden = false;
    $("#move-nav").textContent = "Move to another computer";
    $("#move-title").textContent = "Move to another computer";
    $("#move-how").textContent = "scp, ";
    $("#move-other").textContent = "computer";
    if (sys.quick_switch_hint) {
      $("#hotkey").closest(".row").hidden = true;
      $("#hotkey-linux").hidden = false;
      $("#hotkey-hint").textContent = sys.quick_switch_hint;
      $("#hotkey-copy").onclick = async () => {
        const text = sys.quick_switch_hint.split("\n").pop();
        await attempt(async () => { await invoke("copy_text", { text }); toast("Copied"); });
      };
    }
  },

  // Focus (every AeroSpace hop, every click back from another app): redraw only the page you're
  // on, and only when something changed since the last look. `stamp` is a fingerprint
  // of Palette's files from the core; the first draw is `open`.
  stamp: null,
  async onFocus() {
    // Opened on a page (the picker's Wallpapers button) while this window was hidden.
    const tab = await invoke("pending_tab");
    if (tab) this.show(tab);
    offerArrived(() => this.tab === "apps" && this.renderApps());
    desktop.freshApps(); // the running apps on the Windows / Borders pages
    const now = await invoke("stamp");
    if (now === this.stamp) return;
    this.stamp = now;
    await load();
    await this.redrawTab();
  },

  /** The visible page, drawn again with fresh data, in place (your scroll position stays). */
  async redrawTab() {
    if (this.tab === "apps") return this.renderApps();
    if (this.tab === "general") {
      this.fillGeneral(await invoke("prefs"));
      return this.renderCli();
    }
    if (this.tab === "move") return this.renderExport();
    this.show(this.tab);
  },

  async open() {
    this.stamp = await invoke("stamp");
    await load();
    await this.applySystem();
    const p = await invoke("prefs");
    this.fillGeneral(p);
    this.mark(this.tab);
    await this.renderApps();
    await this.renderExport();
    await this.renderCli();
    if (this.tab === "wallpapers") this.renderWallpapers();
    // First launch: the tour, once per window load.
    if (!p.welcomed && !this.toured) {
      this.toured = true;
      this.show("welcome");
    }
    // Opened on a page (the picker's Wallpapers button) while this window was still loading.
    const tab = await invoke("pending_tab");
    if (tab) this.show(tab);
    offerArrived(() => this.tab === "apps" && this.renderApps());
    desktop.freshApps(); // the running apps on the Windows / Borders pages
  },

  /** General's switches and menus, from `prefs`. */
  fillGeneral(p) {
    $("#hotkey").textContent = pretty(p.hotkey);
    $("#login").checked = p.login;
    $("#favs-only").checked = p.next_cycles === "favourites";
    $("#app-windows").value = p.windows;
    $("#idle-settings").checked = p.close_idle_settings;
    $("#idle-settings-row").hidden = p.windows === "ready";
    $("#menu-click").value = p.menu_click;
    $("#reopen").value = p.reopen;
    $("#log-on").checked = p.log;
    $("#mono-greys").checked = p.monochrome.greys;
    $("#mono-tint").checked = p.monochrome.tint;
  },

  render() {},

  async renderExport() {
    const s = await invoke("sync_prefs");
    $("#exp-walls").checked = s.wallpapers;
    $("#exp-library").checked = s.library;
    $("#exp-configs").checked = true;
    $("#configs-sub").textContent = s.configs.length
      ? `${s.configs.length} from sync.toml: ${s.configs.slice(0, 4).join(", ")}${s.configs.length > 4 ? ", …" : ""}`
      : "None listed in ~/.config/palette/sync.toml";
  },

  async exportNow() {
    const btn = $("#export");
    btn.disabled = true;
    btn.textContent = "Exporting…";
    await attempt(async () => {
      const msg = await invoke("export_dialog", {
        wallpapers: $("#exp-walls").checked,
        library: $("#exp-library").checked,
        configs: $("#exp-configs").checked,
      });
      if (msg) toast(msg);
    });
    btn.disabled = false;
    btn.textContent = "Export…";
  },

  async renderCli() {
    const s = await invoke("cli_status");
    const btn = $("#cli");
    const sub = $("#cli-sub");
    btn.disabled = !s.bundled || s.linked;
    btn.textContent = s.linked ? "Installed" : "Install";
    sub.textContent = !s.bundled ? "Not included in this build"
      : s.linked && s.other ? `Installed. An older copy at ${s.other} may run instead: remove it (cargo uninstall palette), then open a new terminal`
      : s.linked ? "`palette` in your terminal runs the app's copy (~/.local/bin)"
      : s.other ? `You already have one at ${s.other}; Install adds ~/.local/bin/palette`
      : "Adds `palette` to ~/.local/bin so you can use it in a terminal";
  },
};

// ---------------------------------------------------------------- wiring

$("#record").onclick = () => {
  recording = true;
  $("#hotkey").classList.add("recording");
  $("#hotkey").textContent = "Press keys…";
  $("#record").textContent = "Esc to cancel";
};
document.addEventListener("keydown", (e) => { if (recording) recordKey(e); });
$("#login").onchange = async (e) => {
  await attempt(async () => { e.target.checked = await invoke("set_login", { on: e.target.checked }); });
};
$("#app-windows").onchange = (e) => {
  $("#idle-settings-row").hidden = e.target.value === "ready";
  attempt(() => invoke("set_app_prefs", { windows: e.target.value }));
};
$("#idle-settings").onchange = async (e) => {
  await attempt(async () => { e.target.checked = await invoke("set_close_idle_settings", { on: e.target.checked }); });
};
/** Monochrome themes: both switches go through one command; the theme re-renders. */
for (const [id, key] of [["#mono-greys", "greys"], ["#mono-tint", "tint"]]) {
  $(id).onchange = async (e) => {
    await attempt(async () => {
      const m = await invoke("set_monochrome", { [key]: e.target.checked });
      $("#mono-greys").checked = m.greys;
      $("#mono-tint").checked = m.tint;
      await load();
    });
  };
}
$("#reopen").onchange = (e) =>
  attempt(() => invoke("set_reopen", { what: e.target.value }));
$("#menu-click").onchange = (e) =>
  attempt(() => invoke("set_app_prefs", { click: e.target.value }));
$("#log-on").onchange = async (e) => {
  await attempt(async () => { e.target.checked = await invoke("set_log", { on: e.target.checked }); });
};
$("#log-show").onclick = () => attempt(() => invoke("reveal_folder", { what: "log" }));
$("#favs-only").onchange = (e) =>
  attempt(() => invoke("set_next_cycles", { cycle: e.target.checked ? "favourites" : "all" }));
$("#export").onclick = () => settings.exportNow();
$("#sc-on").onchange = () => schedule.save();
for (const id of ["#sc-day", "#sc-night", "#sc-day-bar", "#sc-night-bar", "#sc-mode", "#sc-day-at", "#sc-night-at"]) $(id).onchange = () => schedule.save();
$("#sc-q").addEventListener("input", (e) => schedule.search(e.target.value));
$("#sc-cities").onchange = (e) => schedule.save({ city: e.target.value, lat: null, lon: null });
$("#sc-suggest").onclick = () => schedule.save({ city: schedule.s.suggestion, lat: null, lon: null });
const typed = () => {
  const lat = parseFloat($("#sc-lat").value), lon = parseFloat($("#sc-lon").value);
  if (Number.isFinite(lat) && Number.isFinite(lon)) schedule.save({ city: null, lat, lon });
};
$("#sc-lat").onchange = typed;
$("#sc-lon").onchange = typed;
$("#tour").onclick = () => settings.show("welcome");
$("#gt-search").addEventListener("input", () => settings.drawThemes());
$("#gt-sheet").onclick = async () => {
  await attempt(async () => { await invoke("open_sheet"); toast("Opened the inspection sheet in your browser"); });
};
$("#gt-search").closest(".toolbar").after(chipRow($("#gt-search"), () => settings.drawThemes()));
$("#gt-filter").onchange = () => settings.drawThemes();
$("#gt-install-url").onclick = async () => {
  const url = $("#gt-url").value.trim();
  if (!url) return toast("Paste a GitHub link to an Omarchy theme first");
  $("#gt-offer").hidden = true;
  // A folder, file or picture link can't be a theme: offer the wallpaper browser straight away.
  if (/github\.com\/[^/]+\/[^/]+\/(tree|blob|raw)\/|raw\.githubusercontent\.com|\.(png|jpe?g|webp|heic|tiff)$/i.test(url)) {
    return settings.offerWallpapers(url, "a link to a folder or a picture, not a theme.");
  }
  const failed = await settings.installTheme(url, $("#gt-install-url"));
  $("#gt-install-url").textContent = "Install";
  if (failed?.code === "not-a-theme") {
    settings.offerWallpapers(url, "it has no theme colours (colors.toml).");
  } else if (failed?.code === "too-big") {
    settings.offerWallpapers(url, "it's too big to be a theme; Palette can list its pictures without downloading it all.");
  }
};
$("#gt-url").addEventListener("keydown", (e) => { if (e.key === "Enter") $("#gt-install-url").click(); });
$("#wp-reveal").onclick = () => attempt(() => invoke("reveal_folder", { what: "theme", theme: settings.wpTheme }));
$("#lib-reveal").onclick = () => attempt(() => invoke("reveal_folder", { what: "library" }));
$("#lib-add").onclick = () => settings.libAdd();
$("#gl-go").onclick = () => settings.linkLook();
$("#gl-url").addEventListener("keydown", (e) => { if (e.key === "Enter") settings.linkLook(); });
$("#wl-next").onclick = () => welcome.go(1);
$("#wl-back").onclick = () => welcome.go(-1);
$("#wl-skip").onclick = () => welcome.finish();
document.querySelectorAll(".nav-row").forEach((b) => (b.onclick = () => settings.show(b.dataset.tab)));
listen("open-tab", (e) => settings.show(e.payload));
// The menu bar's Performance Mode tick: keep the Apps page in step if it's showing.
listen("performance", () => { if ($("#apps")?.childElementCount) settings.renderApps(); });
$("#wp-theme").onchange = (e) => { settings.wpTheme = e.target.value; settings.renderWallpapers(); };
$("#wp-add").onclick = async () => {
  await attempt(async () => {
    const n = await invoke("add_wallpapers", { theme: settings.wpTheme });
    if (n) toast(`Added ${n} wallpaper${n === 1 ? "" : "s"} to ${settings.wpTheme}`);
  });
  settings.renderWallpapers();
};
$("#wp-recolour").onclick = () => settings.recolour();
$("#wp-generate").onclick = () => settings.generate();
$("#wp-variant").onclick = () => settings.generate(true);
// Strength is Palette's own; gowall has none.
$("#wp-engine").onchange = () => ($("#wp-strength").hidden = $("#wp-engine").value === "gowall");
$("#nt-pick").onclick = () => { settings.draft = null; settings.ntDraft(); };
// gowall is offered only when it's installed.
invoke("has_gowall").then((yes) => ($("#wp-engine").hidden = !yes)).catch(() => {});
$("#wp-next").onclick = async () => {
  await attempt(() => invoke("step_wallpaper"));
  settings.renderWallpapers();
};
$("#setup").onclick = () => settings.runSetup(false);
$("#remove-all").onclick = () => settings.runSetup(true);
$("#refresh").onclick = async () => {
  await attempt(async () => { const r = await invoke("refresh"); report(r); toast(`Re-applied ${r.theme}`); });
};
$("#check").onclick = () => settings.check();
$("#verify").onclick = () => settings.verify();
$("#co-theme").onchange = (e) => settings.renderColours(e.target.value);
$("#co-reset").onclick = () => {
  if (!armed($("#co-reset"), "Click again to reset")) return toast(`Click again: every colour you changed in ${settings.coTheme} goes back to the original`);
  settings.coEdit({ how: "reset" });
};
$("#copy-help").onclick = async () => {
  await attempt(async () => { await invoke("copy_text", { text: "palette help" }); toast("Copied: palette help"); });
};
$("#import").onclick = () => settings.importPick();
$("#cli").onclick = async () => {
  await attempt(async () => { toast(await invoke("install_cli")); });
  settings.renderCli();
};

start(settings);

// Where things are: each place is a link to its page.
document.querySelectorAll("[data-go]").forEach((b) => { b.onclick = () => settings.show(b.dataset.go); });
