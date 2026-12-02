// Settings' pure logic: no DOM, no Tauri, so node can test it (tests/ui/settings-logic.test.cjs).
// A classic script: in the window it defines `SettingsLogic`; under node, `require` returns it.
"use strict";

const SettingsLogic = (() => {
  /** 1-9, 0: the first ten pages; letters for the desktop pages and help. */
  const NUMBER_TABS = ["apps", "mine", "themes", "wallpapers", "colours", "tools", "setup", "move", "general", "schedule"];
  const LETTER_TABS = { w: "windows", b: "bar", j: "borders", p: "prompt", d: "macos", h: "guide" };

  /** The page a plain key opens, or null. */
  function tabForKey(key) {
    if (/^[0-9]$/.test(key)) return NUMBER_TABS[(Number(key) + 9) % 10];
    return LETTER_TABS[String(key).toLowerCase()] ?? null;
  }

  /** The key shown next to a page in the sidebar, or null. */
  function keyForTab(tab) {
    const n = NUMBER_TABS.indexOf(tab);
    if (n >= 0) return String((n + 1) % 10);
    const letter = Object.keys(LETTER_TABS).find((k) => LETTER_TABS[k] === tab);
    return letter ? letter.toUpperCase() : null;
  }

  /** The page `by` steps from `current` in `tabs` (wraps); the first one when `current` isn't there. */
  function stepTab(tabs, current, by) {
    if (!tabs.length) return null;
    const at = tabs.indexOf(current);
    if (at < 0) return tabs[0];
    return tabs[(at + by + tabs.length) % tabs.length];
  }

  /** The kit's seed from a Palette theme: its background, text and accent, and its own red, green,
   *  yellow and blue as the status colours. The theme's light/dark wins over the OS's. Null when
   *  there's nothing usable (the fallback seed stays). */
  function seedFromTheme(t) {
    const c = t?.colors;
    if (!c || t.invalid || !c.background || !c.foreground || !c.accent) return null;
    const status = {};
    for (const [role, key] of [["danger", "red"], ["success", "green"], ["warning", "yellow"], ["info", "blue"]]) {
      if (c[key]) status[role] = c[key];
    }
    return { seed: { bg: c.background, fg: c.foreground, accent: c.accent, status }, mode: t.mode === "light" ? "light" : "dark" };
  }

  /** The window's tokens for `seed` through the kit (`derive.js`, passed in). The theme's own text is
   *  kept as its author made it, unless it falls under `look.textFloor` (7:1 on this window's
   *  surfaces; rose-pine-dawn's is 6.7): then this window's text is lifted, same hue (the kit's
   *  boostText). Only Settings changes; the theme and the apps it colours don't. */
  function settingsLook(kit, look, seed, mode) {
    const opts = { layout: look.layout, mode };
    const plain = kit.deriveTheme(look.style, seed, opts);
    return kit.contrastReport(plain).text < look.textFloor ? kit.deriveTheme(look.style, seed, { ...opts, boostText: true }) : plain;
  }

  const fold = (s) => String(s || "").toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
  const words = (s) => fold(s).split(/[^a-z0-9]+/).filter(Boolean);

  /** Settings that match every typed word, best first: a word that starts a word of the title, then
   *  one inside the title, then the help text or page name. At most `limit`, each setting once. */
  function findSettings(index, query, limit = 8) {
    const typed = words(query);
    if (!typed.length) return [];
    const seen = new Set();
    const scored = [];
    index.forEach((entry, order) => {
      const key = `${entry.page}\u0000${entry.title}`;
      if (seen.has(key)) return;
      const title = words(entry.title), rest = words(`${entry.help} ${entry.pageTitle}`);
      let score = 0;
      for (const w of typed) {
        if (title.some((x) => x.startsWith(w))) score += 3;
        else if (title.some((x) => x.includes(w))) score += 2;
        else if (rest.some((x) => x.startsWith(w) || x.includes(w))) score += 1;
        else return;
      }
      seen.add(key);
      scored.push({ entry, score, order });
    });
    scored.sort((a, b) => b.score - a.score || a.order - b.order);
    return scored.slice(0, limit).map((s) => s.entry);
  }

  /** Every theme colour key: its name in words, its group on the Colours page (in that page's order)
   *  and its place in the desktop pages' colour menus. Without a group or a place it isn't shown there. */
  const COLOURS = [
    { key: "background", label: "Background", group: "Backgrounds", menu: 15 },
    { key: "dark_background", label: "Terminal black", group: "Backgrounds", menu: 16 },
    { key: "darker_background", label: "Darkest background", group: "Backgrounds", menu: 17 },
    { key: "lighter_background", label: "Panels and tabs", group: "Backgrounds", menu: 18 },
    { key: "selection", label: "Selection (terminals, menus)", group: "Backgrounds", menu: 19 },
    { key: "editor_selection", label: "Editor selection", group: "Backgrounds" },
    { key: "list_selection", label: "List selection" },
    { key: "foreground", label: "Text", group: "Text", menu: 10 },
    { key: "dark_foreground", label: "Secondary text", group: "Text", menu: 13 },
    { key: "light_foreground", label: "Light text", group: "Text", menu: 12 },
    { key: "bright_foreground", label: "Brightest text", group: "Text", menu: 11 },
    { key: "muted", label: "Comments", group: "Text", menu: 14 },
    { key: "accent", label: "Accent", group: "Accent and colours", menu: 1 },
    { key: "red", label: "Red", group: "Accent and colours", menu: 7 },
    { key: "yellow", label: "Yellow", group: "Accent and colours", menu: 5 },
    { key: "green", label: "Green", group: "Accent and colours", menu: 4 },
    { key: "cyan", label: "Cyan", group: "Accent and colours", menu: 3 },
    { key: "blue", label: "Blue", group: "Accent and colours", menu: 2 },
    { key: "magenta", label: "Magenta", group: "Accent and colours", menu: 8 },
    { key: "orange", label: "Orange", group: "Accent and colours", menu: 6 },
    { key: "brown", label: "Brown", group: "Accent and colours", menu: 9 },
    { key: "bright_red", label: "Bright red", group: "Bright colours", menu: 24 },
    { key: "bright_yellow", label: "Bright yellow", group: "Bright colours", menu: 23 },
    { key: "bright_green", label: "Bright green", group: "Bright colours", menu: 22 },
    { key: "bright_cyan", label: "Bright cyan", group: "Bright colours", menu: 21 },
    { key: "bright_blue", label: "Bright blue", group: "Bright colours", menu: 20 },
    { key: "bright_magenta", label: "Bright magenta", group: "Bright colours", menu: 25 },
  ];
  /** Key -> its name in words. */
  const COLOUR_LABELS = Object.fromEntries(COLOURS.map((c) => [c.key, c.label]));
  /** The keys in the desktop pages' colour menus, in their order. */
  const COLOUR_MENU = COLOURS.filter((c) => c.menu).sort((a, b) => a.menu - b.menu).map((c) => c.key);
  /** The Colours page's groups: [title, keys]. */
  const COLOUR_GROUPS = [...new Set(COLOURS.map((c) => c.group).filter(Boolean))]
    .map((group) => [group, COLOURS.filter((c) => c.group === group).map((c) => c.key)]);

  /** Apps in their groups (Settings → Apps and Setup's check), in the groups' order; apps no group
   *  names go under "Other"; empty groups are left out. */
  function groupApps(rows, groups) {
    const byName = new Map(rows.map((r) => [r.name, r]));
    const known = new Set(groups.flatMap(([, names]) => names));
    const other = rows.filter((r) => !known.has(r.name)).map((r) => r.name);
    return [...groups, ["Other", other]]
      .map(([title, names]) => [title, names.map((n) => byName.get(n)).filter(Boolean)])
      .filter(([, items]) => items.length);
  }

  // Called as plain functions: a browser's setTimeout refuses any `this` but the window.
  const pageTimers = { set: (fn, ms) => setTimeout(fn, ms), clear: (id) => clearTimeout(id) };

  const armedState = new WeakMap(); // button -> { timer, disarm } while it waits for the second click

  /** Two-click confirm: the first click arms the button for 4 s (its own contents come back after) and
   *  returns false; the second click disarms it and returns true. A label of "" keeps the contents
   *  (an icon button). `timers` is for tests. */
  function armed(btn, label, timers = pageTimers) {
    const now = armedState.get(btn);
    if (now) { timers.clear(now.timer); now.disarm(); return true; }
    const kept = [...btn.childNodes];
    const disarm = () => { armedState.delete(btn); delete btn.dataset.armed; btn.replaceChildren(...kept); };
    btn.dataset.armed = "1";
    if (label) btn.textContent = label;
    armedState.set(btn, { timer: timers.set(disarm, 4000), disarm });
    return false;
  }

  /** Delayed saves, one per key: a new edit of a key replaces only that key's pending save, so a
   *  quick edit of another key does not lose it. `cancel()` drops every pending save. */
  function keyedTimers(delay, timers = pageTimers) {
    const pending = new Map();
    const cancel = (key) => {
      for (const k of key === undefined ? [...pending.keys()] : [key]) { timers.clear(pending.get(k)); pending.delete(k); }
    };
    const later = (key, fn) => {
      cancel(key);
      pending.set(key, timers.set(() => { pending.delete(key); fn(); }, delay));
    };
    return { later, cancel };
  }

  /** For async renders. Take `const fresh = guard()` before the wait and `if (!fresh()) return` after
   *  it: only the newest call's `fresh()` is true, so a late reply never paints over a newer one. */
  function latest() {
    let n = 0;
    return () => { const mine = ++n; return () => mine === n; };
  }

  return { COLOURS, COLOUR_LABELS, COLOUR_MENU, COLOUR_GROUPS, armed, keyedTimers, latest, settingsLook, NUMBER_TABS, LETTER_TABS, tabForKey, keyForTab, stepTab, seedFromTheme, findSettings, groupApps };
})();

if (typeof module !== "undefined") module.exports = SettingsLogic;
