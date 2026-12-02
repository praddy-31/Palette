// Unit tests for app/ui/desktop-logic.js (the desktop pages' pure logic, no DOM, no Tauri).
"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const L = require("../../app/ui/desktop-logic.js");

const state = (model) => ({ model: { borders: model }, saved: { borders: JSON.stringify(model) }, sending: {} });

test("saves of one page go one at a time, and the last edit is the one that lands", async () => {
  const s = state({ width: 2 });
  const landed = [];
  let running = 0;
  const send = async (model) => {
    const width = model.width;
    assert.equal(++running, 1, "two saves at once");
    await new Promise((r) => setTimeout(r, landed.length ? 1 : 15)); // the first is the slow one
    running--;
    landed.push(width);
    return "done";
  };
  s.model.borders.width = 5;
  const first = L.save(s, "borders", send);
  s.model.borders.width = 8;
  const second = L.save(s, "borders", send);
  const third = L.save(s, "borders", send); // nothing new by then: not sent
  assert.deepEqual(await Promise.all([first, second, third]), ["done", "done", null]);
  assert.deepEqual(landed, [5, 8]);
  assert.equal(L.isDirty(s, "borders"), false);
});

test("save marks what was sent as saved, so an edit made during the save stays unsaved", async () => {
  const s = state({ width: 2 });
  s.model.borders.width = 5;
  await L.save(s, "borders", async () => { s.model.borders.width = 8; }); // dragged on while sending
  assert.equal(L.isDirty(s, "borders"), true, "the 8 was never sent");
});

test("save with no edit during the wait leaves the page clean", async () => {
  const s = state({ width: 2 });
  s.model.borders.width = 5;
  await L.save(s, "borders", async () => {});
  assert.equal(L.isDirty(s, "borders"), false);
});

test("a failed save stays unsaved and passes the error on", async () => {
  const s = state({ width: 2 });
  s.model.borders.width = 5;
  await assert.rejects(L.save(s, "borders", async () => { throw new Error("no"); }), /no/);
  assert.equal(L.isDirty(s, "borders"), true);
});

test("withDefaults fills what is missing before the snapshot, so loading is not an edit", () => {
  const model = { gaps: { outer_top: 10 } };
  L.withDefaults("windows", model);
  const s = { model: { windows: model }, saved: { windows: JSON.stringify(model) } };
  assert.equal(model.gaps.follow_bar, true);
  assert.deepEqual(model.shortcuts, []);
  L.withDefaults("windows", model); // drawing again changes nothing
  assert.equal(L.isDirty(s, "windows"), false);
});

test("withDefaults keeps values the core sent", () => {
  const model = { gaps: { follow_bar: false }, shortcuts: [{ key: "alt-1" }] };
  L.withDefaults("windows", model);
  assert.equal(model.gaps.follow_bar, false);
  assert.equal(model.shortcuts.length, 1);
});

test("fontStyle keeps a style the font has, else Bold, Regular or the first", () => {
  assert.equal(L.fontStyle(["Light", "Italic"], "Italic"), "Italic");
  assert.equal(L.fontStyle(["Regular", "Bold"], "Heavy"), "Bold");
  assert.equal(L.fontStyle(["Regular", "Light"], "Heavy"), "Regular");
  assert.equal(L.fontStyle(["Light", "Thin"], "Heavy"), "Light");
  assert.equal(L.fontStyle([], "Heavy"), "Heavy"); // font not installed: nothing to choose from
});

const bar = () => ({
  pills: [
    { side: "left", items: [{ kind: "workspaces" }] },
    { side: "right", items: [{ kind: "cpu" }, { kind: "mem" }, { kind: "clock" }] },
  ],
});
const kinds = (pills) => pills.map((p) => p.items.map((i) => i.kind).join(",")).join(" | ");

test("undo and redo walk back and forth, and a new change drops what was undone", () => {
  let h = { past: [], future: [], last: '{"a":1}' };
  h = L.record(h, '{"a":2}');
  h = L.record(h, '{"a":2}'); // nothing changed
  h = L.record(h, '{"a":3}');
  assert.deepEqual(h.past, ['{"a":1}', '{"a":2}']);
  const u = L.stepHistory(h, "undo");
  assert.deepEqual(u.bar, { a: 2 });
  assert.equal(u.hist.last, '{"a":2}');
  assert.deepEqual(u.hist.future, ['{"a":3}']);
  assert.deepEqual(L.stepHistory(u.hist, "redo").bar, { a: 3 });
  assert.equal(L.stepHistory({ past: [], future: [], last: "{}" }, "undo"), null);
  assert.equal(L.stepHistory(h, "redo"), null);
  assert.deepEqual(L.record(u.hist, '{"a":9}').future, []);
  assert.deepEqual(h.past, ['{"a":1}', '{"a":2}'], "the old history is left alone");
});

test("the history keeps the last 100 steps", () => {
  let h = { past: [], future: [], last: "0" };
  for (let i = 1; i <= 120; i++) h = L.record(h, String(i));
  assert.equal(h.past.length, 100);
  assert.equal(h.past[0], "20");
});

test("a single-use item can't be added twice", () => {
  const ks = [{ id: "clock", single: true }, { id: "cpu" }];
  const { pills } = bar();
  assert.equal(L.canAdd(ks, pills, "clock"), false);
  assert.equal(L.canAdd(ks, pills, "cpu"), true);
  assert.equal(L.canAdd(ks, pills, "unknown"), true);
  assert.equal(L.canAdd(ks, [{ side: "left", items: [] }], "clock"), true);
});

test("an item moves along its pill and stops at the ends", () => {
  const { pills } = bar();
  const r = L.moveItem(pills, { p: 1, i: 0 }, 1);
  assert.equal(kinds(r.pills), "workspaces | mem,cpu,clock");
  assert.deepEqual(r.sel, { p: 1, i: 1 });
  assert.equal(L.moveItem(pills, { p: 1, i: 0 }, -1), null);
  assert.equal(L.moveItem(pills, { p: 1, i: 2 }, 1), null);
  assert.equal(kinds(pills), "workspaces | cpu,mem,clock", "the bar given is left alone");
});

test("removing an item selects its neighbour, or the pill when it was the only one", () => {
  const { pills } = bar();
  let r = L.removeItem(pills, { p: 1, i: 2 });
  assert.equal(kinds(r.pills), "workspaces | cpu,mem");
  assert.deepEqual(r.sel, { p: 1, i: 1 });
  r = L.removeItem(pills, { p: 1, i: 0 });
  assert.deepEqual(r.sel, { p: 1, i: 0 });
  r = L.removeItem(pills, { p: 0, i: 0 });
  assert.deepEqual(r.sel, { p: 0, i: null });
  assert.equal(r.pills[0].items.length, 0);
});

test("dropping an item before another, on a pill's end, or beside the pills", () => {
  const { pills } = bar();
  // cpu dropped before clock: it lands one place earlier than the index, as it left its own place
  let r = L.dropItem(pills, { p: 1, i: 0 }, { p: 1, i: 2 });
  assert.equal(kinds(r.pills), "workspaces | mem,cpu,clock");
  assert.deepEqual(r.sel, { p: 1, i: 1 });
  // clock dropped before cpu: no shift
  r = L.dropItem(pills, { p: 1, i: 2 }, { p: 1, i: 0 });
  assert.equal(kinds(r.pills), "workspaces | clock,cpu,mem");
  // to the end of another pill
  r = L.dropItem(pills, { p: 1, i: 1 }, { p: 0 });
  assert.equal(kinds(r.pills), "workspaces,mem | cpu,clock");
  assert.deepEqual(r.sel, { p: 0, i: 1 });
  // beside the pills: a pill of its own at the end of the list
  r = L.dropItem(pills, { p: 1, i: 1 }, { side: "center" });
  assert.equal(kinds(r.pills), "workspaces | cpu,clock | mem");
  assert.equal(r.pills[2].side, "center");
  assert.deepEqual(r.sel, { p: 2, i: 0 });
});

test("the fit notes say what to raise", () => {
  const m = (o) => ({ icon_size: 13, label_size: 12, height: 36, pill: { height: 30 }, ...o });
  assert.deepEqual(L.fitMessages(m({})), []);
  assert.match(L.fitMessages(m({ pill: { height: 10 } }))[0], /Text at 13 pt needs pills about 19 pt tall \(now 10\)/);
  assert.match(L.fitMessages(m({ pill: { height: 40 } }))[0], /Pills \(40 pt\) are taller than the bar \(36 pt\)/);
  assert.equal(L.fitMessages(m({ pill: { height: 40 }, height: 20, label_size: 30 })).length, 2, "too small and too tall at once");
});

test("the Bluetooth ring and shape are round(icon size × 1.2) points, as render.rs draws them", () => {
  for (const [icon, points] of [[13.5, 16], [13, 16], [15, 18], [6, 8], [40, 48]]) {
    assert.equal(L.pictureSize(icon), points, `${icon}`);
  }
});

test("a Bluetooth picture never adds a second message to the text's, and none when pills are tall enough", () => {
  const bar = (look, over) => ({ height: 80, icon_size: 30, label_size: 8, pill: { height: 80 },
    pills: [{ items: [{ kind: "clock" }, { kind: "bluetooth", look }] }], ...over });
  for (const look of ["level", "ring", "shape"]) {
    // 36 pt pictures need 38 pt pills; the 30 pt icons already ask for 41.
    assert.deepEqual(L.fitMessages(bar(look, { pill: { height: 41 } })), [], look);
    const msgs = L.fitMessages(bar(look, { pill: { height: 37 } }));
    assert.equal(msgs.length, 1, look);
    assert.match(msgs[0], /^Text at 30 pt needs pills about 41 pt tall \(now 37\)/);
  }
});

test("workspace shortcuts are the ones How many keeps in step", () => {
  const s = (key, run, mode = "main") => ({ key, run: [].concat(run), mode });
  assert.equal(L.shortcutAuto(s("alt-3", "workspace 3"), "alt", 5), true);
  assert.equal(L.shortcutAuto(s("alt-shift-3", "move-node-to-workspace 3"), "alt", 5), true);
  assert.equal(L.shortcutAuto(s("alt-5", "workspace 5"), "alt", 5), true, "the last of How many");
  assert.equal(L.shortcutAuto(s("alt-6", "workspace 6"), "alt", 5), false, "beyond How many");
  assert.equal(L.shortcutAuto(s("alt-3", "workspace 4"), "alt", 5), false, "another command");
  assert.equal(L.shortcutAuto(s("alt-3", "workspace 3", "resize"), "alt", 5), false, "another mode");
  assert.equal(L.shortcutAuto(s("ctrl-3", "workspace 3"), "alt", 5), false, "another modifier");
  assert.equal(L.shortcutAuto(s("alt-3", ["workspace 3", "layout tiles"]), "alt", 5), false, "several commands");
});

test("a key twice in one mode is counted twice", () => {
  const c = L.shortcutCounts([{ mode: "main", key: "alt-h" }, { mode: "main", key: "alt-h" }, { mode: "resize", key: "alt-h" }]);
  assert.deepEqual(c, { "main alt-h": 2, "resize alt-h": 1 });
});

test("key names as AeroSpace writes them", () => {
  assert.equal(L.aerospaceKey("KeyH"), "h");
  assert.equal(L.aerospaceKey("Digit3"), "3");
  assert.equal(L.aerospaceKey("Numpad7"), "keypad7");
  assert.equal(L.aerospaceKey("F11"), "f11");
  assert.equal(L.aerospaceKey("Backquote"), "backtick");
  assert.equal(L.aerospaceKey("ArrowLeft"), "left");
  assert.equal(L.aerospaceKey("CapsLock"), null);
});

test("the prompt sign is escaped for Starship and read back as typed", () => {
  assert.equal(L.signStyled("❯", "green"), "[❯](bold green)");
  assert.equal(L.signStyled("$(x)", "red"), "[\\$\\(x\\)](bold red)");
  for (const sign of ["❯", "$", "[a]", "a\\b", "(x)"]) assert.equal(L.signShown(L.signStyled(sign, "green")), sign);
  assert.equal(L.signShown("plain"), "plain");
  assert.equal(L.signShown(undefined), "");
});

test("a backup is named by its date; a name that isn't a date stays as it is", () => {
  assert.equal(L.backupWhen("original"), "original");
  assert.match(L.backupWhen("2026-10-17T051246Z-1"), /17 Oct/);
});

test("a module moves between prompt blocks, or within one", () => {
  const blocks = [{ modules: ["a", "b", "c"] }, { modules: ["d"] }];
  const ids = (bs) => bs.map((b) => b.modules.join("")).join("|");
  assert.equal(ids(L.moveModule(blocks, { b: 0, i: 0 }, 1, 1)), "bc|da");
  assert.equal(ids(L.moveModule(blocks, { b: 0, i: 0 }, 0, 3)), "bca|d", "to the end of its own block");
  assert.equal(ids(L.moveModule(blocks, { b: 0, i: 2 }, 0, 0)), "cab|d");
  assert.equal(ids(blocks), "abc|d", "the blocks given are left alone");
});

test("the desktop pages' files never define one method twice (the last one loaded would win silently)", () => {
  const fs = require("node:fs"), path = require("node:path");
  const dir = path.join(__dirname, "../../app/ui");
  const owner = {}, twice = [];
  for (const f of fs.readdirSync(dir).filter((f) => /^desktop.*\.js$/.test(f) && f !== "desktop-logic.js")) {
    for (const [, name] of fs.readFileSync(path.join(dir, f), "utf8").matchAll(/^  (?:async )?(\w+)\([^\n]*\) \{/gm)) {
      if (owner[name]) twice.push(`${name}: ${owner[name]} and ${f}`);
      owner[name] = f;
    }
  }
  assert.ok(Object.keys(owner).length > 50, "found no methods: has the file layout changed?");
  assert.deepEqual(twice, []);
});
