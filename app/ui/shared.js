// Shared by every window (loaded first): the command bridge (`invoke`, `Problem`), theme
// list, toasts, small DOM helpers, the hotkey recorder, and `start(view)`. No framework, no
// build step: Tauri serves these files and `window.__TAURI__` (withGlobalTauri) talks to
// app/src/*.rs. Each window then loads its own script: picker.js, overlay.js, or
// settings.js with settings-*.js, welcome.js, schedule.js and desktop*.js.
"use strict";

const tauriInvoke = window.__TAURI__.core.invoke;

/** A command that failed. Prints as its message (so `toast(String(e))` reads as before);
 *  `code` and `subject` name the cause when the app can act on it (`src/problem.rs`:
 *  not-installed, no-such-theme, theme-active, name-taken, no-theme-yet, not-a-theme,
 *  too-big, needs-permission). */
class Problem extends Error {
  constructor(e) {
    super(typeof e === "string" ? e : e?.message ?? String(e));
    this.code = e?.code ?? null;
    this.subject = e?.subject ?? null;
  }
  toString() { return this.message; }
}
const invoke = (cmd, args) => tauriInvoke(cmd, args).catch((e) => { throw new Problem(e); });
const { listen } = window.__TAURI__.event;
const VIEW = document.body.dataset.view; // "picker" | "overlay" | "settings"
const $ = (sel) => document.querySelector(sel);

let themes = [];
let thumbs = new Map(); // name -> Promise<data URL | null>

const thumb = (name) => {
  if (!thumbs.has(name)) thumbs.set(name, invoke("thumbnail", { name }).catch(() => null));
  return thumbs.get(name);
};

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") node.className = v;
    else if (k === "style") Object.assign(node.style, v);
    else if (k.startsWith("on")) node.addEventListener(k.slice(2), v);
    else if (v === false || v == null) continue; // a boolean attribute that's off (disabled)
    else node.setAttribute(k, v);
  }
  for (const c of children) if (c != null) node.append(c);
  return node;
}

/** Run `fn`; if it fails, show the message as an error toast and give back undefined. */
async function attempt(fn) {
  try { return await fn(); } catch (e) { toast(String(e), true); }
}

/** A button whose handler gets the button itself (to disable it while it works). */
function btnEl(label, onclick, cls = "btn") {
  const b = el("button", { class: cls }, label);
  b.onclick = () => onclick(b);
  return b;
}

/** A row in the settings layout: title and help on the left, controls on the right. */
function settingRow(title, sub, ...controls) {
  return el("div", { class: "row" },
    el("div", {}, el("div", { class: "title" }, title), sub ? el("div", { class: "sub" }, sub) : null),
    ...controls);
}

// ---------------------------------------------------------------- shared

/** The name a theme is shown by (`palette rename`): its display name, else its folder's. */
function shownName(t) { return t.title || t.name; }

/** Paint the window itself in the active theme. */
function paintChrome() {
  const cur = themes.find((t) => t.current && !t.invalid) || themes.find((t) => !t.invalid);
  if (!cur) return;
  const c = cur.colors;
  const root = document.documentElement.style;
  root.setProperty("--bg", c.background);
  root.setProperty("--bg-dark", c.dark_background);
  root.setProperty("--surface", c.lighter_background);
  root.setProperty("--sel", c.selection);
  // Text on the selection: the brightest text, the one the readability fixes keep readable
  // there (normal and secondary text aren't checked on it).
  root.setProperty("--on-sel", c.bright_foreground);
  root.setProperty("--fg", c.foreground);
  root.setProperty("--dim", c.dark_foreground);
  root.setProperty("--muted", c.muted);
  root.setProperty("--accent", c.accent);
  root.setProperty("--red", c.red);
  // Native controls (a dropdown's open list) follow the theme's light or dark.
  root.setProperty("color-scheme", cur.mode === "light" ? "light" : "dark");
  // Settings derives its whole look from the theme (settings-theme.js); other windows ignore this.
  document.dispatchEvent(new CustomEvent("palette:theme", { detail: cur }));
}

let toastTimer;
function toast(text, error = false, ms = error ? 5000 : 2200) {
  const t = $("#toast");
  t.textContent = text;
  t.classList.remove("action", "report");
  t.classList.toggle("error", error);
  t.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove("show"), ms);
}

/** "Switched to X · Undo" in the picker (5 s; the button undoes it). */
function undoToast(theme) {
  const t = $("#toast");
  const undo = el("button", { class: "btn" }, "Undo");
  undo.onclick = () => picker.step("undo");
  t.replaceChildren(el("span", {}, "Switched to ", el("b", {}, theme)), undo);
  t.classList.remove("error");
  t.classList.add("show", "action");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove("show", "action"), 5000);
}

/** "2 low-contrast pairs" and the report, for a badge (`palette check`).
 *  `fixable`: a theme you have (the picker), so the report offers Fix and Edit;
 *  a Get themes card isn't installed yet, so it only shows the report. */
function contrastBadge(t, long = false, fixable = !long) {
  const n = t.contrast?.length || 0;
  if (!n) return null;
  const what = `${n} low-contrast pair${n === 1 ? "" : "s"}`;
  const text = `${what} in ${t.name}:\n• ${t.contrast.join("\n• ")}`;
  // Click (not just hover) shows the report: tooltips are slow to appear in
  // the menu bar window. Settings → Colours lists it with an Apply per pair.
  return el("span", {
    class: "badge warn", role: "button", title: text,
    onclick: (e) => { e.stopPropagation(); fixable ? reportToast(t, text) : toast(text, false, 8000); },
  }, long ? what : `◐ ${n}`);
}

/** The contrast report with "Fix all" (every suggested colour) and "Edit
 *  colours…" (Settings → Colours). Stays 20 s, long enough to read. */
function reportToast(t, text) {
  const box = $("#toast");
  const close = () => box.classList.remove("show", "action", "report");
  const fix = el("button", { class: "btn primary" }, "Fix all");
  fix.onclick = async (e) => {
    e.stopPropagation();
    fix.disabled = true;
    try {
      const [changed, problems] = await invoke("edit_colours", { name: t.name, how: "fix" });
      await load();
      view.render();
      if (problems.length) toast(problems.join(" · "), true);
      else toast(`${t.name}: ${changed.length} colour${changed.length === 1 ? "" : "s"} adjusted (Settings → Colours to undo)`, false, 4000);
    } catch (err) { toast(String(err), true); }
  };
  const edit = el("button", { class: "btn" }, "Edit colours…");
  edit.onclick = async (e) => {
    e.stopPropagation();
    close();
    await invoke("open_settings_tab", { tab: `colours:${t.name}` });
    if (VIEW !== "settings") invoke("hide");
  };
  const later = el("button", { class: "btn" }, "Close");
  later.onclick = (e) => { e.stopPropagation(); close(); };
  box.replaceChildren(el("div", { class: "rep" }, text), el("div", { class: "acts" }, fix, edit, later));
  box.classList.remove("error");
  box.classList.add("show", "action", "report");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(close, 20000);
}

function report(result) {
  if (result.problems.length) toast(result.problems.join(" · "), true);
}

async function load() {
  themes = await invoke("themes");
  thumbs = new Map(); // wallpapers may have changed since last time
  paintChrome();
  if (!document.body.classList.contains("window")) await paintGlass();
}

/** Palette's own glass on the picker and quick switcher: the panel fills the window
 *  (macOS's blur covers all of it) and its background lets the desktop through. */
async function paintGlass() {
  let g = { kind: "solid", opacity: 1 };
  try { g = await invoke("palette_glass"); } catch { /* an older core: solid */ }
  document.body.classList.toggle("glass", g.kind !== "solid");
  document.documentElement.style.setProperty("--panel-alpha", `${Math.round(g.opacity * 100)}%`);
}

/** A row of word chips for a search box: a click adds the word to the box, or takes
 *  it out; another word of the same kind replaces it (light replaces dark). */
function chipRow(input, onchange) {
  const row = el("div", { class: "chips", role: "group", "aria-label": "Search by look" });
  const paint = () => {
    const now = SharedLogic.words(input.value);
    row.querySelectorAll(".chip").forEach((b) => b.classList.toggle("on", now.includes(b.dataset.w)));
  };
  for (const group of SharedLogic.CHIP_GROUPS) {
    for (const w of group) {
      row.append(el("button", { class: "chip", type: "button", "data-w": w, onclick: () => {
        input.value = SharedLogic.toggleWord(input.value, w, group);
        paint();
        onchange();
      } }, w));
    }
  }
  input.addEventListener("input", paint);
  paint();
  return row;
}



// ---------------------------------------------------------------- hotkey recorder

const { pretty, keyName, hotkeyCombo } = SharedLogic;

let recording = false;
async function recordKey(e) {
  e.preventDefault();
  const btn = $("#hotkey");
  if (e.key === "Escape") {
    recording = false;
    btn.classList.remove("recording");
    $("#record").textContent = "Change…";
    btn.textContent = pretty(await invoke("get_hotkey"));
    return;
  }
  const key = keyName(e.code);
  if (!key) return; // a modifier on its own: keep waiting
  const combo = hotkeyCombo(e, key);
  recording = false;
  btn.classList.remove("recording");
  $("#record").textContent = "Change…";
  try {
    btn.textContent = pretty(await invoke("set_hotkey", { combo }));
    toast(`Quick switch is now ${btn.textContent}`);
  } catch (err) {
    btn.textContent = pretty(await invoke("get_hotkey"));
    toast(String(err), true);
  }
}

// An app an import brought configs for is installed now. Asked once per app (then a
// row in Settings → Apps keeps the offer). Palette runs nothing: "Use it" adds Palette's line
// to the imported config; starting SketchyBar is the person's own `brew services start`.
let arrivedShown = false;
async function offerArrived(after) {
  if (arrivedShown || document.querySelector(".arrived")) return;
  const list = await invoke("arrived").catch(() => []);
  const a = list.find((x) => x.state === "ask");
  if (!a) return;
  arrivedShown = true;
  const close = () => box.remove();
  const answer = async (use) => {
    close();
    try {
      const problems = await invoke("answer_arrived", { id: a.id, useIt: use });
      if (use) toast(problems.length ? problems.join(" · ") : `${a.name} uses your imported config, in Palette's colours`, problems.length > 0);
    } catch (e) { toast(String(e), true); }
    if (after) after();
  };
  const copy = () => invoke("copy_text", { text: a.start }).then(() => toast("Copied: paste it into Terminal")).catch((e) => toast(String(e), true));
  const box = el("div", { class: "arrived", role: "dialog", "aria-label": `${a.name} is installed` },
    el("div", { class: "arrived-card" },
      el("div", { class: "title" }, `${a.name} is installed`),
      el("div", { class: "sub" }, `Use the config you imported from your other Mac? Palette adds its colour line to it (backed up first).`
        + (a.start ? " Then start it yourself:" : "")),
      a.start ? el("code", { class: "arrived-cmd" }, a.start) : null,
      el("div", { class: "arrived-btns" },
        el("button", { class: "btn", onclick: () => answer(false) }, "Not now"),
        a.start ? el("button", { class: "btn", onclick: copy }, "Copy the start command") : null,
        el("button", { class: "btn primary", onclick: () => answer(true) }, "Use it"))));
  document.body.append(box);
  box.querySelector(".btn.primary").focus();
}

/** Run a window's view: draw it once every script of the page has loaded, again on each
 *  focus (windows are hidden, not closed, until idle), and after any switch. A view with
 *  its own `onFocus` (Settings) decides for itself what a focus redraws. */
function start(view) {
  window.addEventListener("focus", () => (view.onFocus ? view.onFocus() : view.open()));
  listen("theme-changed", async () => { await load(); view.render(); });
  document.addEventListener("DOMContentLoaded", () => view.open());
}
