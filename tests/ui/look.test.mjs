// Settings' look through the real kit (vendor/ui-kit/derive.js): readable text in every bundled theme.
import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const L = require("../../app/ui/settings-logic.js");
const kit = await import("../../app/ui/vendor/ui-kit/derive.js");
const LOOK = { style: "rex", layout: "calm", textFloor: 7 };

/** Every bundled theme's colors.toml (key = "#hex" lines, and `mode = "light"` for a light one). */
function bundled() {
  const root = fileURLToPath(new URL("../../themes/", import.meta.url));
  return readdirSync(root).filter((n) => { try { readFileSync(`${root}${n}/colors.toml`); return true; } catch { return false; } }).map((name) => {
    const toml = readFileSync(`${root}${name}/colors.toml`, "utf8");
    const colors = Object.fromEntries([...toml.matchAll(/^\s*(\w+)\s*=\s*"(#[0-9a-fA-F]{6})"/gm)].map((m) => [m[1], m[2]]));
    return { name, mode: /^\s*mode\s*=\s*"light"/m.test(toml) ? "light" : "dark", colors };
  });
}

test("text in Settings reads at 7:1 or more in every bundled theme", () => {
  const themes = bundled();
  assert.ok(themes.length >= 20, `found ${themes.length} themes`);
  for (const t of themes) {
    const from = L.seedFromTheme(t);
    assert.ok(from, `${t.name}: no seed`);
    const r = kit.contrastReport(L.settingsLook(kit, LOOK, from.seed, from.mode));
    assert.ok(r.text >= 7, `${t.name}: text ${r.text}`);
    assert.ok(r["text-2"] >= 4.5, `${t.name}: secondary text ${r["text-2"]}`);
  }
});

test("a theme's text is kept as its author made it when it already reads", () => {
  const tokyo = { mode: "dark", colors: { background: "#1a1b26", foreground: "#a9b1d6", accent: "#7aa2f7" } };
  const from = L.seedFromTheme(tokyo);
  assert.equal(L.settingsLook(kit, LOOK, from.seed, from.mode).colors.text, "#a9b1d6");
});

test("a theme whose text is under the floor gets it lifted in Settings only, same hue", () => {
  const dawn = { mode: "light", colors: { background: "#faf4ed", foreground: "#575279", accent: "#d7827e" } };
  const from = L.seedFromTheme(dawn);
  const look = L.settingsLook(kit, LOOK, from.seed, from.mode);
  assert.notEqual(look.colors.text, "#575279");
  assert.ok(kit.contrastReport(look).text >= 7);
  assert.ok(Math.abs(kit.oklch(look.colors.text).h - kit.oklch("#575279").h) < 3, "hue kept");
  assert.equal(dawn.colors.foreground, "#575279", "the theme itself is untouched");
});
