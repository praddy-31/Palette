// Unit tests for app/ui/settings-logic.js (Settings' pure logic, no DOM, no Tauri).
// Run: node --test tests/ui/   (also run by `cargo test`, tests/ui_logic.rs, when node is installed)
"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const L = require("../../app/ui/settings-logic.js");

// ---------------------------------------------------------------- seedFromTheme

const tokyo = { name: "tokyo-night", mode: "dark", colors: {
  background: "#1a1b26", foreground: "#a9b1d6", accent: "#7aa2f7", red: "#f7768e",
  green: "#9ece6a", yellow: "#e0af68", blue: "#7aa2f7" } };

test("seedFromTheme takes background, text and accent, and the theme's named status colours", () => {
  const { seed, mode } = L.seedFromTheme(tokyo);
  assert.equal(mode, "dark");
  assert.deepEqual(seed, { bg: "#1a1b26", fg: "#a9b1d6", accent: "#7aa2f7",
    status: { danger: "#f7768e", success: "#9ece6a", warning: "#e0af68", info: "#7aa2f7" } });
});

test("seedFromTheme keeps the theme's own light/dark, whatever the OS says", () => {
  const latte = { ...tokyo, mode: "light", colors: { ...tokyo.colors, background: "#eff1f5" } };
  assert.equal(L.seedFromTheme(latte).mode, "light");
});

test("seedFromTheme leaves out a status colour the theme doesn't have (the kit derives it)", () => {
  const { seed } = L.seedFromTheme({ ...tokyo, colors: { ...tokyo.colors, yellow: undefined } });
  assert.equal("warning" in seed.status, false);
});

test("seedFromTheme gives null for no theme or a broken one, so the fallback stays", () => {
  assert.equal(L.seedFromTheme(null), null);
  assert.equal(L.seedFromTheme({ name: "x", invalid: "bad", colors: {} }), null);
  assert.equal(L.seedFromTheme({ name: "x", colors: { background: "#000000" } }), null);
});

// ---------------------------------------------------------------- findSettings

const index = [
  { page: "general", pageTitle: "General", title: "Quick switch shortcut", help: "Opens the quick-switch overlay from anywhere" },
  { page: "general", pageTitle: "General", title: "Open at login", help: "Starts quietly in the menu bar" },
  { page: "apps", pageTitle: "Apps", title: "Ghostty", help: "" },
  { page: "schedule", pageTitle: "Schedule", title: "Switch by time of day", help: "A day theme from sunrise" },
  { page: "move", pageTitle: "Move to another Mac", title: "Include wallpapers", help: "Every theme's backgrounds" },
];

test("findSettings matches every word, in a title, help text or page name", () => {
  assert.deepEqual(L.findSettings(index, "login").map((r) => r.title), ["Open at login"]);
  assert.deepEqual(L.findSettings(index, "sunrise").map((r) => r.title), ["Switch by time of day"]);
  assert.deepEqual(L.findSettings(index, "move wallpapers").map((r) => r.title), ["Include wallpapers"]);
  assert.deepEqual(L.findSettings(index, "login sunrise"), []);
});

test("findSettings puts title matches first, and word starts before words inside", () => {
  const ix = [
    { page: "a", pageTitle: "A", title: "Theme pill", help: "" },
    { page: "b", pageTitle: "B", title: "Bar", help: "shows the theme" },
    { page: "c", pageTitle: "C", title: "Day theme", help: "" },
  ];
  assert.deepEqual(L.findSettings(ix, "theme").map((r) => r.title), ["Theme pill", "Day theme", "Bar"]);
});

test("findSettings ignores case and accents in what you type, and an empty query finds nothing", () => {
  assert.equal(L.findSettings(index, "  GHOSTTY ").length, 1);
  assert.deepEqual(L.findSettings(index, "   "), []);
});

test("findSettings caps the list and drops the same setting listed twice", () => {
  const many = Array.from({ length: 30 }, (_, i) => ({ page: "p", pageTitle: "P", title: `Glass ${i}`, help: "" }));
  assert.equal(L.findSettings(many, "glass").length, 8);
  assert.equal(L.findSettings(many, "glass", 3).length, 3);
  const twice = [index[1], { ...index[1] }];
  assert.equal(L.findSettings(twice, "login").length, 1);
});

// ---------------------------------------------------------------- groupApps

const GROUPS = [["Desktop", ["sketchybar", "wallpaper"]], ["Terminals", ["ghostty", "kitty"]]];

test("groupApps keeps the group order and the app order inside each group", () => {
  const rows = [{ name: "kitty" }, { name: "wallpaper" }, { name: "ghostty" }, { name: "sketchybar" }];
  assert.deepEqual(L.groupApps(rows, GROUPS).map(([t, items]) => [t, items.map((a) => a.name)]),
    [["Desktop", ["sketchybar", "wallpaper"]], ["Terminals", ["ghostty", "kitty"]]]);
});

test("groupApps puts apps no group names under Other, and leaves out empty groups", () => {
  const rows = [{ name: "ghostty" }, { name: "brand-new-app" }];
  assert.deepEqual(L.groupApps(rows, GROUPS).map(([t, items]) => [t, items.map((a) => a.name)]),
    [["Terminals", ["ghostty"]], ["Other", ["brand-new-app"]]]);
});

// ---------------------------------------------------------------- stepTab

test("stepTab wraps around both ends and starts from the first tab when the current one is hidden", () => {
  const tabs = ["apps", "mine", "themes"];
  assert.equal(L.stepTab(tabs, "themes", 1), "apps");
  assert.equal(L.stepTab(tabs, "apps", -1), "themes");
  assert.equal(L.stepTab(tabs, "mine", 1), "themes");
  assert.equal(L.stepTab(tabs, "bar", 1), "apps");
  assert.equal(L.stepTab([], "apps", 1), null);
});

// ---------------------------------------------------------------- keys

test("the keys reach the same pages as before the rewrite (the owner's keys, 14d)", () => {
  assert.deepEqual(L.NUMBER_TABS, ["apps", "mine", "themes", "wallpapers", "colours", "tools", "setup", "move", "general", "schedule"]);
  assert.deepEqual(L.LETTER_TABS, { w: "windows", b: "bar", j: "borders", p: "prompt", d: "macos", h: "guide" });
  assert.equal(L.tabForKey("1"), "apps");
  assert.equal(L.tabForKey("0"), "schedule");
  assert.equal(L.tabForKey("J"), "borders");
  assert.equal(L.tabForKey("x"), null);
  assert.equal(L.keyForTab("schedule"), "0");
  assert.equal(L.keyForTab("guide"), "H");
  assert.equal(L.keyForTab("welcome"), null);
});

// ---------------------------------------------------------------- armed, keyedTimers

/** Just enough of a button and of setTimeout/clearTimeout to run armed() and keyedTimers(). */
function fakeButton(...kids) {
  const b = { dataset: {}, childNodes: kids };
  b.replaceChildren = (...n) => { b.childNodes = n; };
  Object.defineProperty(b, "textContent", { set: (t) => { b.childNodes = [t]; } });
  return b;
}
function fakeTimers() {
  let next = 1;
  const t = { jobs: new Map() };
  t.set = (fn, ms) => { t.jobs.set(next, { fn, ms }); return next++; };
  t.clear = (id) => { t.jobs.delete(id); };
  t.fire = () => { const all = [...t.jobs]; t.jobs.clear(); all.forEach(([, j]) => j.fn()); };
  return t;
}

test("armed: the first click asks, the second runs it", () => {
  const t = fakeTimers();
  const b = fakeButton("Delete");
  assert.equal(L.armed(b, "Click again", t), false);
  assert.deepEqual(b.childNodes, ["Click again"]);
  assert.equal(L.armed(b, "Click again", t), true);
});

test("armed: an icon button keeps its icon, and gets it back after the wait", () => {
  const t = fakeTimers();
  const icon = { tag: "span.ic" };
  const b = fakeButton(icon);
  L.armed(b, "Click again", t);
  t.fire();
  assert.deepEqual(b.childNodes, [icon], "the same icon node is back");
  assert.equal(b.dataset.armed, undefined);
});

test("armed: an empty label leaves the button as it is while armed", () => {
  const icon = { tag: "span.ic" };
  const b = fakeButton(icon);
  L.armed(b, "", fakeTimers());
  assert.deepEqual(b.childNodes, [icon]);
  assert.equal(b.dataset.armed, "1", "still marked, for the red style");
});

test("armed: after the confirm it asks again, and the label is gone at once", () => {
  const t = fakeTimers();
  const icon = { tag: "span.ic" };
  const b = fakeButton(icon);
  L.armed(b, "Click again", t);
  assert.equal(L.armed(b, "Click again", t), true);
  assert.deepEqual(b.childNodes, [icon], "contents restored on the second click");
  assert.equal(L.armed(b, "Click again", t), false, "a third click asks again");
});

test("keyedTimers: quick edits of two keys are both saved", () => {
  const t = fakeTimers(), saved = [];
  const saves = L.keyedTimers(600, t);
  saves.later("red", () => saved.push("red"));
  saves.later("blue", () => saved.push("blue"));
  t.fire();
  assert.deepEqual(saved.sort(), ["blue", "red"]);
});

test("keyedTimers: a new edit of the same key replaces its pending save", () => {
  const t = fakeTimers(), saved = [];
  const saves = L.keyedTimers(600, t);
  saves.later("red", () => saved.push("first"));
  saves.later("red", () => saved.push("second"));
  t.fire();
  assert.deepEqual(saved, ["second"]);
});

test("keyedTimers: cancel(key) drops one key, cancel() drops all", () => {
  const t = fakeTimers(), saved = [];
  const saves = L.keyedTimers(600, t);
  saves.later("red", () => saved.push("red"));
  saves.later("blue", () => saved.push("blue"));
  saves.cancel("red");
  t.fire();
  assert.deepEqual(saved, ["blue"]);
  saves.later("a", () => saved.push("a"));
  saves.later("b", () => saved.push("b"));
  saves.cancel();
  t.fire();
  assert.deepEqual(saved, ["blue"]);
});

// ---------------------------------------------------------------- latest

test("latest: replies that arrive in the wrong order paint only the newest", async () => {
  const guard = L.latest(), painted = [];
  const render = async (name, wait) => {
    const fresh = guard();
    await new Promise((r) => setTimeout(r, wait)); // the backend's slow reply
    if (fresh()) painted.push(name);
  };
  await Promise.all([render("A", 30), render("B", 5)]); // B asked last, answered first
  await Promise.all([render("C", 5), render("D", 30)]); // D asked last, answered last
  assert.deepEqual(painted, ["B", "D"]);
});

test("latest: a lone call is always fresh", async () => {
  const fresh = L.latest()();
  await null;
  assert.equal(fresh(), true);
});

// A browser's setTimeout only works when called on the window: `timers.set(...)` throws there.
test("the default timers work in a browser, where setTimeout refuses any other `this`", () => {
  const real = { set: globalThis.setTimeout, clear: globalThis.clearTimeout };
  const own = (fn) => function (...args) {
    if (this !== undefined && this !== globalThis) throw new TypeError("Illegal invocation");
    return fn(...args);
  };
  globalThis.setTimeout = own(() => 1);
  globalThis.clearTimeout = own(() => {});
  try {
    const button = { childNodes: [], dataset: {}, replaceChildren() {} };
    assert.equal(L.armed(button, "Click again"), false);
    assert.equal(L.armed(button, "Click again"), true);
    const saves = L.keyedTimers(600);
    saves.later("red", () => {});
    saves.cancel("red");
  } finally { globalThis.setTimeout = real.set; globalThis.clearTimeout = real.clear; }
});

// ---------------------------------------------------------------- colour keys

test("the one colour table: each key once, named, and every key of colors.toml in it", () => {
  const spec = require("node:fs").readFileSync(require("node:path").join(__dirname, "../../docs/THEME_SPEC.md"), "utf8");
  const rows = spec.split("## `colors.toml`")[1].split("\n## ")[0].split("\n").filter((l) => /^\| `/.test(l));
  const want = rows.flatMap((l) => [...l.split("|")[1].matchAll(/`(\w+)`/g)].map((m) => m[1])).filter((k) => k !== "mode");
  assert.ok(want.length >= 25, "the spec's key table was not read");
  const keys = L.COLOURS.map((c) => c.key);
  assert.equal(new Set(keys).size, keys.length, "a key twice");
  assert.deepEqual(want.filter((k) => !keys.includes(k)), []);
  assert.deepEqual(L.COLOURS.filter((c) => !c.label), []);
  assert.deepEqual(want.filter((k) => !L.COLOUR_MENU.includes(k)), [], "a colour the menus leave out");
  assert.deepEqual(want.filter((k) => !L.COLOUR_GROUPS.some(([, ks]) => ks.includes(k))), [], "a colour the Colours page leaves out");
});

test("the menus and the Colours page keep their own order", () => {
  assert.deepEqual(L.COLOUR_MENU.slice(0, 3), ["accent", "blue", "cyan"]);
  assert.deepEqual(L.COLOUR_MENU.slice(-2), ["bright_red", "bright_magenta"]);
  assert.deepEqual(new Set(L.COLOURS.map((c) => c.menu).filter(Boolean)).size, L.COLOUR_MENU.length, "two keys share a place");
  assert.deepEqual(L.COLOUR_GROUPS.map(([title]) => title), ["Backgrounds", "Text", "Accent and colours", "Bright colours"]);
  assert.deepEqual(L.COLOUR_GROUPS[0][1], ["background", "dark_background", "darker_background", "lighter_background", "selection", "editor_selection"]);
  assert.equal(L.COLOUR_MENU.includes("editor_selection"), false, "only the Colours page edits it");
  assert.equal(L.COLOUR_LABELS.list_selection, "List selection");
});
