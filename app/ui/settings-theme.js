// Settings' colours and sizes: the ui-design-styles kit (vendor/ui-kit, copied unchanged) turns
// the active Palette theme into every token the window uses. Preset: the "rex" colour ladder
// (made for Palette-themed apps) with the "calm" layout (a quiet native Mac settings window).
// The only file in Settings with colour literals: the fallback seeds, used until the themes load
// (tokens.css holds the same fallback, generated from these, so the first paint isn't unstyled).
"use strict";

const SETTINGS_LOOK = {
  style: "rex",
  layout: "calm",
  textFloor: 7,
  // Tokyo Night and Catppuccin Latte, two of Palette's bundled themes.
  fallback: {
    dark: { bg: "#1a1b26", fg: "#a9b1d6", accent: "#7aa2f7" },
    light: { bg: "#eff1f5", fg: "#4c4f69", accent: "#1e66f5" },
  },
};

/** The kit (an ES module), loaded once from this classic script; the icons with it. */
const kitReady = Promise.all([import("./vendor/ui-kit/derive.js"), import("./vendor/ui-kit/icons.js")])
  .then(([derive]) => derive)
  .catch((e) => { console.warn("palette: the UI kit didn't load", e); return null; });

/** Paint Settings in theme `t` (the active one), or the OS's fallback when there is none. Only the
 *  latest call paints: an earlier one still waiting for the kit never overwrites a newer theme. */
let paintCount = 0;
async function paintSettings(t) {
  const mine = ++paintCount;
  const kit = await kitReady;
  if (!kit || mine !== paintCount) return;
  const from = SettingsLogic.seedFromTheme(t);
  const mode = from?.mode ?? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
  const seed = from?.seed ?? SETTINGS_LOOK.fallback[mode];
  const look = SettingsLogic.settingsLook(kit, SETTINGS_LOOK, seed, mode);
  kit.applyTheme(look);
}

// shared.js paints every window when the themes load or change; Settings follows here.
document.addEventListener("palette:theme", (e) => paintSettings(e.detail));
paintSettings(null);
