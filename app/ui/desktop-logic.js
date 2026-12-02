// The desktop pages' pure logic: no DOM, no Tauri, so node can test it (tests/ui/desktop-logic.test.cjs).
// A classic script: in the window it defines `DesktopLogic`; under node, `require` returns it.
"use strict";

const DesktopLogic = (() => {
  /** Fill what an older core leaves out. Called once when a page loads, before its settings are
   *  taken as saved: drawing must never change the model, or "Unsaved changes" shows with no edit. */
  function withDefaults(tool, model) {
    if (tool === "windows") {
      if (model.gaps && model.gaps.follow_bar === undefined) model.gaps.follow_bar = true;
      model.shortcuts ||= [];
    }
    return model;
  }

  /** `state` holds `model[tool]` (being edited) and `saved[tool]` (JSON of what is saved). */
  function isDirty(state, tool) { return JSON.stringify(state.model[tool]) !== state.saved[tool]; }

  /** Send the settings; what was sent is what counts as saved. An edit made while the save was
   *  running therefore stays unsaved (the page still shows Apply, borders send it on their timer).
   *  One save at a time, as two could land in either order; null when there was nothing left to send. */
  async function save(state, tool, send) {
    while (state.sending[tool]) await state.sending[tool];
    if (!isDirty(state, tool)) return null;
    const sent = JSON.stringify(state.model[tool]);
    const run = send(state.model[tool]);
    state.sending[tool] = run.then(() => {}, () => {});
    try {
      const result = await run;
      state.saved[tool] = sent;
      return result;
    } finally { delete state.sending[tool]; }
  }

  /** The style a font should use: the current one if the font has it, else Bold, Regular or its first. */
  function fontStyle(have, current) {
    if (!have.length || have.includes(current)) return current;
    return have.includes("Bold") ? "Bold" : have.includes("Regular") ? "Regular" : have[0];
  }

  /** Undo and redo for the bar (every change is a step until Apply). `hist` is `{past, future, last}`,
   *  each entry the bar as JSON; nothing is changed in place. */
  function record(hist, now) {
    if (now === hist.last) return hist;
    return { past: [...hist.past, hist.last].slice(-100), future: [], last: now };
  }

  /** One step back (`dir` "undo") or forward ("redo"): `{hist, bar}`, or null when there is none. */
  function stepHistory(hist, dir) {
    const [from, to] = dir === "undo" ? [hist.past, hist.future] : [hist.future, hist.past];
    if (!from.length) return null;
    const last = from[from.length - 1];
    const moved = { from: from.slice(0, -1), to: [...to, hist.last] };
    const [past, future] = dir === "undo" ? [moved.from, moved.to] : [moved.to, moved.from];
    return { hist: { past, future, last }, bar: JSON.parse(last) };
  }

  /** Can this kind go on the bar: a single-use kind only when none is there yet. */
  function canAdd(kinds, pills, kind) {
    const k = kinds.find((x) => x.id === kind);
    if (!k || !k.single) return true;
    return !pills.some((p) => p.items.some((i) => i.kind === kind));
  }

  /** The chosen item one place along its pill (`by` is -1 or 1): `{pills, sel}`, or null at the end. */
  function moveItem(pills, sel, by) {
    const items = [...pills[sel.p].items];
    const j = sel.i + by;
    if (j < 0 || j >= items.length) return null;
    [items[sel.i], items[j]] = [items[j], items[sel.i]];
    return { pills: pills.map((p, n) => (n === sel.p ? { ...p, items } : p)), sel: { p: sel.p, i: j } };
  }

  /** The chosen item taken out; the selection falls on its neighbour, or on the pill when it was the last. */
  function removeItem(pills, sel) {
    const items = pills[sel.p].items.filter((_, n) => n !== sel.i);
    return {
      pills: pills.map((p, n) => (n === sel.p ? { ...p, items } : p)),
      sel: { p: sel.p, i: items.length ? Math.min(sel.i, items.length - 1) : null },
    };
  }

  /** An item dragged from `from` ({p, i}) to `at`: before item `at.i` of pill `at.p`, to the end of
   *  that pill, or (`at.side`) into a new pill at the end of the list, for the core to place. */
  function dropItem(pills, from, at) {
    const item = pills[from.p].items[from.i];
    const taken = pills.map((p, n) => (n === from.p ? { ...p, items: p.items.filter((_, k) => k !== from.i) } : p));
    if (at.side) {
      return { pills: [...taken, { side: at.side, items: [item] }], sel: { p: taken.length, i: 0 } };
    }
    let i = at.i ?? pills[at.p].items.length;
    if (from.p === at.p && from.i < i) i -= 1;
    const items = [...taken[at.p].items];
    items.splice(i, 0, item);
    return { pills: taken.map((p, n) => (n === at.p ? { ...p, items } : p)), sel: { p: at.p, i } };
  }

  /** A Bluetooth ring's diameter and shape's height per point of icon size. The bar draws them with
   *  the same factor: `BLUETOOTH_PICTURE` in `src/desktop/bar/render.rs`. */
  const BLUETOOTH_PICTURE = 1.2;

  /** That size in whole points, within what `rings.js` draws. */
  function pictureSize(iconSize) {
    return Math.min(64, Math.max(8, Math.round(iconSize * BLUETOOTH_PICTURE)));
  }

  /** What to tell the person when pills and what's in them don't fit (Pills never grow by themselves). */
  function fitMessages(m) {
    const size = Math.max(m.icon_size, m.label_size);
    const need = Math.ceil(size * 1.3) + 2;
    const msgs = [];
    const pictured = (m.pills || []).some((p) => p.items.some((i) => i.kind === "bluetooth" && (i.look === "ring" || i.look === "shape")));
    const picture = pictured ? pictureSize(m.icon_size) : 0;
    if (m.pill.height < need) {
      msgs.push(`Text at ${size} pt needs pills about ${need} pt tall (now ${m.pill.height}): raise Pills → Height, or make the text smaller.`);
    } else if (picture && m.pill.height < picture + 2) {
      // Only when the text's message doesn't already ask for taller pills.
      msgs.push(`Bluetooth pictures at ${picture} pt need pills about ${picture + 2} pt tall (now ${m.pill.height}): raise Pills → Height, or make the icons smaller.`);
    }
    if (m.pill.height > m.height) {
      msgs.push(`Pills (${m.pill.height} pt) are taller than the bar (${m.height} pt), so their tops and bottoms are cut off: raise Bar → Height.`);
    }
    return msgs;
  }

  /** A workspace shortcut Palette keeps in step with How many (modifier-N, modifier-shift-N). */
  function shortcutAuto(s, modifier, workspaces) {
    const n = Number(s.key.split("-").pop());
    return s.mode === "main" && n >= 1 && n <= workspaces && s.run.length === 1
      && ((s.key === `${modifier}-${n}` && s.run[0] === `workspace ${n}`)
        || (s.key === `${modifier}-shift-${n}` && s.run[0] === `move-node-to-workspace ${n}`));
  }

  /** How many times each "mode key" pair is used: more than one is a clash. */
  function shortcutCounts(list) {
    const counts = {};
    for (const s of list) counts[`${s.mode} ${s.key}`] = (counts[`${s.mode} ${s.key}`] || 0) + 1;
    return counts;
  }

  const AEROSPACE_KEYS = { Minus: "minus", Equal: "equal", Period: "period", Comma: "comma", Slash: "slash", Backslash: "backslash",
    Quote: "quote", Semicolon: "semicolon", Backquote: "backtick", BracketLeft: "leftSquareBracket", BracketRight: "rightSquareBracket",
    Space: "space", Enter: "enter", Escape: "esc", Backspace: "backspace", Tab: "tab", PageUp: "pageUp", PageDown: "pageDown",
    Home: "home", End: "end", Delete: "forwardDelete", IntlBackslash: "sectionSign", ArrowLeft: "left", ArrowRight: "right",
    ArrowUp: "up", ArrowDown: "down", NumpadEnter: "keypadEnter", NumpadAdd: "keypadPlus", NumpadSubtract: "keypadMinus",
    NumpadMultiply: "keypadMultiply", NumpadDivide: "keypadDivide", NumpadDecimal: "keypadDecimalMark", NumpadEqual: "keypadEqual", NumLock: "keypadClear" };

  /** A key's `event.code` as AeroSpace writes it, or null when it can't be bound. */
  function aerospaceKey(code) {
    return AEROSPACE_KEYS[code] || code.match(/^Key([A-Z])$/)?.[1].toLowerCase() || code.match(/^Digit(\d)$/)?.[1]
      || (code.match(/^Numpad(\d)$/) && `keypad${code.slice(6)}`) || (code.match(/^F(\d+)$/) && code.toLowerCase()) || null;
  }

  /** Starship's `[sign](bold green)` written for a sign, its special characters escaped. */
  function signStyled(sign, colour) {
    return `[${sign.replace(/[\\[\]()$]/g, (c) => `\\${c}`)}](bold ${colour})`;
  }

  /** The sign inside `[sign](style)` with the escapes undone; anything else as typed. */
  function signShown(v) {
    const hit = /^\[(.*)\]\([^)]*\)$/.exec(v || "");
    return hit ? hit[1].replace(/\\(.)/g, "$1") : (v || "");
  }

  /** A backup's name (2026-10-17T051246Z-1) as a local date and time; any other name as it is. */
  function backupWhen(name) {
    const m = name.match(/^(\d{4})-(\d\d)-(\d\d)T(\d\d)(\d\d)(\d\d)Z/);
    if (!m) return name;
    const d = new Date(Date.UTC(+m[1], m[2] - 1, +m[3], +m[4], +m[5], +m[6]));
    return d.toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  /** A module dragged inside the Prompt's blocks: block `d.b`, place `d.i` to block `bi`, place `i`. */
  function moveModule(blocks, d, bi, i) {
    const id = blocks[d.b].modules[d.i];
    if (d.b === bi && d.i < i) i -= 1;
    return blocks.map((b, n) => {
      let modules = b.modules;
      if (n === d.b) modules = modules.filter((_, k) => k !== d.i);
      if (n === bi) { modules = [...modules]; modules.splice(i, 0, id); }
      return n === d.b || n === bi ? { ...b, modules } : b;
    });
  }

  return { withDefaults, isDirty, save, fontStyle, record, stepHistory, canAdd, moveItem, removeItem, dropItem, pictureSize, fitMessages,
    shortcutAuto, shortcutCounts, aerospaceKey, signStyled, signShown, backupWhen, moveModule };
})();

if (typeof module !== "undefined") module.exports = DesktopLogic;
