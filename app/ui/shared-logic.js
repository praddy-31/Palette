// What every window shares that needs no DOM: key names for the hotkey, the words on the search
// chips. A classic script: in the window it defines `SharedLogic`; under node, `require` returns it
// (tests/ui/shared-logic.test.cjs).
"use strict";

const SharedLogic = (() => {
  const SYMBOLS = { ctrl: "⌃", alt: "⌥", shift: "⇧", cmd: "⌘" };

  /** `ctrl+alt+p` as shown: ⌃⌥P. */
  const pretty = (combo) =>
    combo.split("+").map((p) => SYMBOLS[p] || (p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1))).join("");

  /** `KeyT` → `t`, `Digit5` → `5`, `ArrowUp` → `up`, `F5` → `f5`; null for a key the hotkey can't use. */
  function keyName(code) {
    if (/^Key[A-Z]$/.test(code)) return code.slice(3).toLowerCase();
    if (/^Digit\d$/.test(code)) return code.slice(5);
    if (/^F\d{1,2}$/.test(code)) return code.toLowerCase();
    const named = { Space: "space", ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right", Tab: "tab", Enter: "enter" };
    return named[code] || null;
  }

  /** The hotkey a key press makes: `ctrl+alt+shift+cmd+` for the held modifiers, then the key. */
  function hotkeyCombo(e, key) {
    return [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "cmd", key].filter(Boolean).join("+");
  }

  /** The words the chips offer; words in one group exclude each other (dark or light). */
  const CHIP_GROUPS = [["dark", "light"], ["warm", "cool"], ["calm", "vivid", "mono"],
    ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"]];

  const words = (text) => text.trim().toLowerCase().split(/\s+/).filter(Boolean);

  /** A search box's text after a click on chip `w` of `group`: the word comes out if it was in, else
   *  it goes in and replaces another of its group (light replaces dark). The colours (the long
   *  group) only exclude themselves, so two colours can be searched together. */
  function toggleWord(text, w, group) {
    let now = words(text);
    const on = now.includes(w);
    now = now.filter((x) => !(group.length < 8 ? group.includes(x) : x === w));
    if (!on) now.push(w);
    return now.join(" ");
  }

  return { pretty, keyName, hotkeyCombo, CHIP_GROUPS, words, toggleWord };
})();

if (typeof module !== "undefined") module.exports = SharedLogic;
