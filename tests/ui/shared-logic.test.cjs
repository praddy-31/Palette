// Unit tests for app/ui/shared-logic.js (key names and search chips, no DOM).
"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const L = require("../../app/ui/shared-logic.js");

test("a hotkey is shown with the Mac's symbols", () => {
  assert.equal(L.pretty("ctrl+alt+p"), "⌃⌥P");
  assert.equal(L.pretty("cmd+shift+space"), "⌘⇧Space");
  assert.equal(L.pretty("ctrl+f5"), "⌃F5");
});

test("key names: letters, digits, function keys and arrows; others can't be a hotkey", () => {
  assert.equal(L.keyName("KeyT"), "t");
  assert.equal(L.keyName("Digit5"), "5");
  assert.equal(L.keyName("F12"), "f12");
  assert.equal(L.keyName("ArrowUp"), "up");
  assert.equal(L.keyName("Space"), "space");
  assert.equal(L.keyName("ShiftLeft"), null);
  assert.equal(L.keyName("Minus"), null);
});

test("the combo lists the held modifiers in a fixed order, then the key", () => {
  assert.equal(L.hotkeyCombo({ metaKey: true, ctrlKey: true }, "k"), "ctrl+cmd+k");
  assert.equal(L.hotkeyCombo({ shiftKey: true, altKey: true }, "up"), "alt+shift+up");
  assert.equal(L.hotkeyCombo({}, "f5"), "f5");
  assert.equal(L.hotkeyCombo({ metaKey: true, shiftKey: true, altKey: true, ctrlKey: true }, "p"), "ctrl+alt+shift+cmd+p");
});

const group = (w) => L.CHIP_GROUPS.find((g) => g.includes(w));

test("a chip adds its word, and a second click takes it out", () => {
  assert.equal(L.toggleWord("", "warm", group("warm")), "warm");
  assert.equal(L.toggleWord("warm", "warm", group("warm")), "");
  assert.equal(L.toggleWord("Calm  Tokyo", "calm", group("calm")), "tokyo");
});

test("a word replaces another of its group (light for dark), but colours can be combined", () => {
  assert.equal(L.toggleWord("dark nord", "light", group("light")), "nord light");
  assert.equal(L.toggleWord("warm calm", "cool", group("cool")), "calm cool");
  assert.equal(L.toggleWord("calm tokyo", "vivid", group("vivid")), "tokyo vivid");
  assert.equal(L.toggleWord("red", "blue", group("blue")), "red blue");
  assert.equal(L.toggleWord("red blue", "red", group("red")), "blue");
});
