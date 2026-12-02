// Settings → Apps: which apps follow the theme, Performance mode, and each app's own options
// (glass, font, Zed, Obsidian, a pinned theme, an imported config waiting).
//
// Drawing: the whole page once (built off-screen and swapped in at once, so the scroll position
// stays); after that a change redraws only the rows of the app it touched (`redrawApp`), and keeps
// keyboard focus on the same control. Performance mode locks every app's glass, so it redraws all.
"use strict";

// Terminals with a Glass control (`palette glass`), and when each one shows a change.
const GLASS_NOTES = {
  ghostty: "Opacity changes show after quitting and reopening Ghostty.",
  kitty: "The first time, quit and reopen kitty; after that it updates live.",
  alacritty: "Your alacritty.toml wins if it sets opacity or blur too.",
  wezterm: "Updates live.",
  dispatch: "Updates live (within 2 s). Dispatch stops at 60 % see-through so text stays readable.",
  easyplots: "The launcher's background. Updates when it opens and live while it's open. No limit: above 60 % see-through text gets hard to read, and EasyPlots' Settings warns.",
  palette: "The picker and the quick switcher. Shows the next time one opens. Blurred uses macOS's own frosted glass (no strength for the blur).",
  "herdr-app": "Clear makes Palette's Herdr theme see-through; turn on Frost below so the desktop shows through. The desktop shows from about 70 strength; Herdr's top and bottom bars and parts of the sidebar stay solid. Updates live.",
  "habit-tracker": "The Mac app's window. Updates within 2 s while it follows Palette's colours, otherwise when the window comes to the front. Stops at 60 % see-through, like Dispatch.",
};

const GLASS_NAMES = { own: "Yours", solid: "Solid", blurred: "Blurred", clear: "Clear",
  "liquid-glass": "Liquid", "liquid-clear": "Liquid clear" };

const BLUR_HELP = {
  ghostty: "How frosted: 20 is Ghostty's default",
  kitty: "How frosted (kitty stops at 64)",
  alacritty: "Alacritty only has blur on (above 0) or off",
  wezterm: "How frosted",
  dispatch: "How frosted (like Ghostty's: 20 is light)",
  easyplots: "How frosted (like Ghostty's: 20 is light)",
  "habit-tracker": "How frosted (like Ghostty's: 20 is light)",
};

Object.assign(settings, {
  /** The last data the page was drawn from: { rows, p, waiting, choices }. */
  appsData: null,

  async appsFetch() {
    const [rows, p, waiting, choices] = await Promise.all([invoke("apps"), invoke("prefs"),
      invoke("arrived").catch(() => []), invoke("pin_choices").catch(() => [])]);
    this.appsData = { rows, p, waiting, choices };
    return this.appsData;
  },

  async renderApps() {
    const box = $("#apps");
    if (!this.appsData && !box.childElementCount) box.replaceChildren(skeletonRows(6));
    let d;
    try { d = await this.appsFetch(); } catch (e) {
      // Keep what was drawn last; say what went wrong above it.
      box.querySelector(":scope > .callout")?.remove();
      if (box.querySelector(".skel")) box.replaceChildren();
      return box.prepend(errorCallout(e, () => this.renderApps()));
    }
    const page = document.createDocumentFragment();
    page.append(...this.performanceRows(d.p));
    // Palette's own windows: not an app it themes, so no switch; only their glass.
    page.append(el("h2", {}, "Palette"),
      el("div", { class: "row", "data-app": "palette" },
        el("div", {}, el("div", { class: "title" }, "Picker and quick switcher"),
          el("div", { class: "sub" }, "Palette's own windows, in the theme's colours"))),
      ...this.paletteGlass(d.p));
    for (const [title, items] of SettingsLogic.groupApps(d.rows, GROUPS)) {
      page.append(el("h2", {}, title));
      for (const a of items) page.append(...this.appRows(a, d));
    }
    const keep = this.focusKey();
    box.replaceChildren(page);
    this.refocus(keep);
  },

  /** Redraw only `name`'s rows (its switch, pin, glass, font…), in place. */
  async redrawApp(name) {
    let d;
    try { d = await this.appsFetch(); } catch (e) { return toast(String(e), true); }
    const old = [...document.querySelectorAll(`#apps [data-app="${CSS.escape(name)}"]`)];
    if (!old.length) return this.renderApps();
    const a = d.rows.find((r) => r.name === name);
    const fresh = name === "palette"
      ? [old[0], ...this.paletteGlass(d.p)]
      : a ? this.appRows(a, d) : [];
    const keep = this.focusKey();
    old[0].before(...fresh);
    for (const n of old) if (!fresh.includes(n)) n.remove();
    this.refocus(keep);
  },

  /** Palette's own glass rows, tagged so `redrawApp("palette")` finds them. */
  paletteGlass(p) {
    const rows = this.glassRows("palette", "Palette", p);
    for (const r of rows) r.dataset.app = "palette";
    return rows;
  },

  /** Which control has focus (`data-k`), so a redraw can give it back. */
  focusKey() { return document.activeElement?.closest?.("#apps [data-k]")?.dataset.k ?? null; },
  refocus(k) {
    if (!k) return;
    const c = document.querySelector(`#apps [data-k="${CSS.escape(k)}"]`);
    if (c && !c.disabled) c.focus({ preventScroll: true });
  },

  /** A switch (an `<input type=checkbox>`), disabled while `onchange` runs. */
  switchEl(checked, k, onchange, label) {
    const sw = el("input", { type: "checkbox", class: "switch", "data-k": k, "aria-label": label });
    sw.checked = checked;
    sw.onchange = () => { sw.disabled = true; onchange(sw.checked, sw); };
    return sw;
  },

  /** One app: its row (switch, Set up, pin), then the options that belong to it. Every row carries
   *  `data-app`, so `redrawApp` finds them all. */
  appRows(a, d) {
    const { p, waiting, choices } = d;
    const [label, what] = LABELS[a.name] || [a.name];
    const sw = this.switchEl(a.on, `${a.name}:on`, () => this.toggle(a.name, sw), `Theme ${label}`);
    // Installed but never wired (new in this version, or added after init).
    const setup = a.can_wire
      ? el("button", { class: "btn sm order-1", "data-k": `${a.name}:setup`, onclick: (e) => { e.preventDefault(); this.setUp(a.name, e.currentTarget); } }, "Set up")
      : null;
    const extra = a.name === "wallpaper" || a.name === "appearance";
    const state = !a.on ? "off: keeps its own look" : extra ? null : a.detail;
    const sub = [what, state].filter(Boolean).join(" · ");
    const pin = a.pinnable && a.on && a.installed ? this.pinControl(a, label, choices) : null;
    // The switch first in the label (a click on the row toggles it), shown last (CSS order).
    const rows = [el("label", { class: `row app-row${a.installed ? "" : " absent"}`, "data-app": a.name },
      el("div", {}, el("div", { class: "title" }, label), el("div", { class: "sub" }, sub)),
      sw, setup, pin)];
    const live = a.on && a.installed;
    const w = waiting.find((x) => x.id === a.name);
    if (w) rows.push(this.arrivedRow(w));
    if (a.name === "obsidian" && live) rows.push(...this.obsidianRows(p));
    if (a.name === "zed" && live) rows.push(...this.zedRows(p));
    if (GLASS_NOTES[a.name] && live) rows.push(...this.glassRows(a.name, label, p));
    if (p.fonts?.[a.name] && live) rows.push(this.fontRow(a.name, label, p));
    for (const r of rows) r.dataset.app = a.name;
    return rows;
  },

  // The colours this app gets, and the theme it keeps (Follows = the main theme).
  pinControl(a, label, choices) {
    const pinned = choices.find(([n]) => n === a.pin);
    const select = el("select", {
      class: `field select pin${a.pin ? " on" : ""}`, "data-k": `${a.name}:pin`,
      "aria-label": `${label}: theme`,
      title: a.pin ? `${label} keeps ${pinned?.[1] ?? a.pin} whatever you switch to` : `Keep ${label} on one theme whatever you switch to`,
    },
      el("option", { value: "", selected: !a.pin }, "Follows the theme"),
      ...(a.pin && !pinned ? [el("option", { value: a.pin, selected: "" }, `${a.pin} (gone)`)] : []),
      ...choices.map(([n, t]) => el("option", { value: n, selected: n === a.pin }, n === a.pin ? `Pinned: ${t}` : t)));
    select.onchange = async () => {
      select.disabled = true;
      const theme = select.value || null;
      await attempt(async () => {
        const problems = await invoke("set_pin", { name: a.name, theme });
        const shown = choices.find(([n]) => n === theme)?.[1];
        toast(theme ? `${label} keeps ${shown}` : `${label} follows the theme again`, problems.length > 0);
      });
      await this.redrawApp(a.name);
    };
    return el("span", { class: "pinbox order-1" },
      a.pin ? el("span", { class: "ic pin-mark", "data-icon": "pin", "data-size": "12", title: "Pinned" }) : null,
      el("span", { class: "dots", title: `The colours ${label} gets` },
        ...a.swatches.map((c) => el("i", { style: { background: c } }))),
      select);
  },

  // Performance mode: one switch, and which parts it covers (each can be left out).
  performanceRows(prefs) {
    const p = prefs.performance;
    const save = async (args, what) => {
      await attempt(async () => {
        await invoke("set_performance", args);
        toast(what);
      });
      // Locks or unlocks every app's glass: the whole page.
      await this.renderApps();
    };
    const out = [];
    if (p.on) {
      out.push(el("div", { class: "callout info perf-banner", role: "status" },
        el("span", { class: "ic", "data-icon": "zap" }),
        el("span", {}, el("b", {}, "Performance mode is on. "),
          p.glass ? "Every glass window is solid, so the Glass controls below are locked; " : "",
          "your own looks come back when you turn it off (here or in the menu bar).")));
    }
    out.push(el("h2", {}, "Performance"));
    out.push(el("label", { class: "row" },
      el("div", {}, el("div", { class: "title" }, "Performance mode"),
        el("div", { class: "sub" }, "Easier on the GPU and battery. Your own looks come back when you turn it off. Also in the menu bar")),
      this.switchEl(p.on, "perf:on", (v) => save({ on: v }, v ? "Performance mode on" : "Performance mode off: your looks are back"), "Performance mode")));
    const PARTS = [
      ["glass", "Solid windows", "Ghostty, kitty, Alacritty, WezTerm, Dispatch, EasyPlots, Habit Tracker, Zed and Palette's own"],
      ["bar", "Opaque bar", "SketchyBar's pills and background fully opaque, no blur, when Palette manages it (Bar page)"],
      ["borders", "Plain window borders", "JankyBorders without glow and HiDPI, when Palette manages it"],
      ["stats", "Slower bar", "Stats (CPU, GPU, temperature…) 10× less often, e.g. every 30 s instead of 3; the other pills that refresh on a timer 3× less often (Time left every 10 minutes); the clock as always"],
    ];
    for (const [part, title, sub] of PARTS) {
      out.push(el("label", { class: "row nested" },
        el("div", {}, el("div", { class: "title" }, title), el("div", { class: "sub" }, sub)),
        this.switchEl(p[part], `perf:${part}`, (v) => save({ part, value: v }, `Performance mode: ${title.toLowerCase()} ${v ? "included" : "left out"}`), title)));
    }
    return out;
  },

  // Obsidian's active pane: two options under its row (when the editor is split).
  obsidianRows(p) {
    const option = (key, title, sub, on) => {
      const sw = this.switchEl(on, `obsidian:${key}`, async (v) => {
        try {
          await invoke("set_obsidian_look", { [key]: v });
          toast(`Obsidian: ${title.toLowerCase()} ${v ? "on" : "off"}`);
        } catch (e) {
          sw.checked = !v;
          toast(String(e), true);
        }
        sw.disabled = false;
      }, title);
      return el("label", { class: "row nested" },
        el("div", {}, el("div", { class: "title" }, title), el("div", { class: "sub" }, sub)), sw);
    };
    return [option("ring", "Ring around the active pane", "In the theme's accent, when the editor is split", p.obsidian_ring),
      option("dim", "Fade the other panes", "A little, so the one you're in stands out", p.obsidian_dim)];
  },

  /** A segmented control: one button per choice, the chosen one pressed. */
  segmented(k, choices, chosen, locked, pick) {
    return el("div", { class: "segmented", role: "group" }, ...choices.map(([value, label]) => el("button", {
      type: "button", "data-k": `${k}:${value}`, "aria-pressed": String(value === chosen), disabled: locked,
      onclick: (e) => { e.preventDefault(); if (value !== chosen) pick(value, label); },
    }, label)));
  },

  /** A slider that only saves (its number already shows the value), so nothing redraws. */
  sliderRow(k, title, sub, value, max, locked, save) {
    const out = el("span", { class: "range-value" }, `${value}`);
    const input = el("input", { type: "range", class: "range", min: "0", max: String(max), step: "5", value: String(value),
      disabled: locked, "data-k": k, "aria-label": title });
    input.oninput = () => { out.textContent = input.value; };
    input.onchange = () => save(Number(input.value));
    return el("div", { class: "row nested" },
      el("div", {}, el("div", { class: "title" }, title), el("div", { class: "sub" }, sub)),
      el("div", { class: "controls" }, input, out));
  },

  // Zed's window under its row: Solid / Blurred / Clear, and how see-through.
  zedRows(p) {
    const locked = p.performance.on && p.performance.glass;
    const save = async (args, what, redraw = true) => {
      await attempt(async () => {
        await invoke("set_zed_look", args);
        toast(`Zed: ${what}`);
      });
      if (redraw) await this.redrawApp("zed");
    };
    const rows = [el("div", { class: "row nested wrap" },
      el("div", {}, el("div", { class: "title" }, "Glass"),
        el("div", { class: "sub" }, "Blurred: frosted, see-through window. Clear: see-through, no blur")),
      this.segmented("zed:glass", [["off", "Solid"], ["blurred", "Blurred"], ["clear", "Clear"]], p.zed_glass, locked,
        (k, label) => save({ glass: k }, label === "Solid" ? "solid window" : `${label.toLowerCase()} glass`)))];
    if (p.zed_glass !== "off") {
      rows.push(this.sliderRow("zed:strength", "Strength", "How see-through: 0 solid, 100 fully clear", p.zed_strength, 100, locked,
        (v) => save({ strength: v }, `glass strength ${v}`, false)));
    }
    return rows;
  },

  // Installed since an import; the offer the popup made, kept here after "Not now".
  arrivedRow(w) {
    const use = async () => {
      await attempt(async () => {
        const problems = await invoke("answer_arrived", { id: w.id, useIt: true });
        toast(problems.length ? problems.join(" · ") : `${w.name} uses your imported config, in Palette's colours`, problems.length > 0);
      });
      await this.redrawApp(w.id);
    };
    const copy = () => invoke("copy_text", { text: w.start }).then(() => toast("Copied: paste it into Terminal")).catch((e) => toast(String(e), true));
    return el("div", { class: "row nested wrap" },
      el("div", {}, el("div", { class: "title" }, "Imported from your other Mac"),
        el("div", { class: "sub" }, `Installed since your import. Use the imported config: Palette adds its colour line (backed up first).${w.start ? ` Start it yourself with ${w.start}.` : ""}`)),
      el("div", { class: "controls" },
        w.start ? btnEl("Copy start command", copy) : null,
        btnEl("Use it", use, "btn primary")));
  },

  // An app's font under its row: size and family, each "yours" when empty.
  fontRow(app, label, prefs) {
    const f = prefs.fonts[app];
    const save = async (args, what) => {
      await attempt(async () => {
        await invoke("set_font", { app, ...args });
        toast(`${label}: ${what}`);
      });
      await this.redrawApp(app);
    };
    const sizeBox = el("input", { class: "field font-size", type: "number", min: "6", max: "48", step: "0.5",
      placeholder: "yours", value: f.size ?? "", title: "Points; empty = your own size", "data-k": `${app}:size`, "aria-label": `${label} font size in points` });
    sizeBox.onchange = () => {
      const v = sizeBox.value.trim();
      if (!v) return save({ clearSize: true }, "your own font size");
      const n = Number(v);
      if (!(n >= 6 && n <= 48)) {
        sizeBox.value = f.size ?? "";
        sizeBox.setAttribute("aria-invalid", "true");
        setTimeout(() => sizeBox.removeAttribute("aria-invalid"), 2500);
        return toast("A font size goes from 6 to 48 points", true);
      }
      save({ size: n }, `font size ${n}`);
    };
    const family = el("select", { class: "field select font-family", "data-k": `${app}:family`, "aria-label": `${label} font` },
      el("option", { value: "" }, "Your own font"),
      ...(f.family ? [el("option", { value: f.family, selected: "" }, f.family)] : []));
    invoke("font_families").then((all) => {
      const nerd = all.filter((x) => /nerd/i.test(x)), rest = all.filter((x) => !/nerd/i.test(x));
      const group = (title, fs) => el("optgroup", { label: title }, ...fs.map((x) => el("option", { value: x, selected: x === f.family }, x)));
      const missing = f.family && !all.includes(f.family) ? [el("option", { value: f.family, selected: "" }, `${f.family} (not installed)`)] : [];
      family.replaceChildren(el("option", { value: "", selected: !f.family }, "Your own font"), ...missing,
        ...(nerd.length ? [group("Nerd Fonts", nerd)] : []), group("Other fonts", rest));
    }).catch(() => {});
    family.onchange = () => family.value
      ? save({ family: family.value }, `font ${family.value}`)
      : save({ clearFamily: true }, "your own font");
    const where = ["zed", "vscodium"].includes(app)
      ? `Palette changes just this key in ${label}'s settings.json and puts yours back when you pick your own again`
      : app === "alacritty"
        ? "Alacritty lets your own [font] lines win over Palette's: remove them for these to show"
        : app === "ghostty"
          ? "A choice here wins over your Ghostty config. A window you zoomed (⌘+/⌘−) keeps its zoom until ⌘0"
          : `A choice here wins over your ${label} config`;
    return el("div", { class: "row nested wrap" },
      el("div", {}, el("div", { class: "title" }, "Font"),
        el("div", { class: "sub" }, `${f.size || f.family ? "" : "Yours: Palette writes nothing. "}${where}.`)),
      el("div", { class: "controls" }, family, sizeBox, el("span", { class: "unit" }, "pt")));
  },

  // A window's glass under its row: Yours / Solid / Blurred / Clear (Ghostty: also Liquid), how
  // see-through, and how much blur.
  glassRows(app, label, prefs) {
    const g = prefs.glass[app];
    const save = async (args, what, redraw = true) => {
      await attempt(async () => {
        await invoke("set_glass", { app, ...args });
        toast(`${label}: ${what}`);
      });
      if (redraw) await this.redrawApp(app);
    };
    const perf = prefs.performance;
    const locked = perf.on && perf.glass;
    const about = (locked ? "Solid while Performance mode is on; this is the look it comes back to. " : "")
      + (g.kind === "own" ? `Yours: Palette leaves it to your ${label} config. ${GLASS_NOTES[app]}` : GLASS_NOTES[app]);
    // `wrap`: the buttons go under the text when both don't fit (one word per line before).
    const rows = [el("div", { class: "row nested wrap" },
      el("div", {}, el("div", { class: "title" }, "Glass"), el("div", { class: "sub clamp" }, about)),
      this.segmented(`${app}:glass`, g.kinds.map((k) => [k, GLASS_NAMES[k]]), g.kind, locked,
        (k) => save({ kind: k }, k === "own" ? "your own window setting" : k === "solid" ? "solid window" : `${GLASS_NAMES[k].toLowerCase()} glass`)))];
    if (g.kind === "own" || g.kind === "solid") return rows;
    rows.push(this.sliderRow(`${app}:strength`, "Strength", "How see-through: 0 solid, 100 fully clear", g.strength, 100, locked,
      (v) => save({ strength: v }, `glass strength ${v}`, false)));
    if (app === "herdr-app") {
      // The blur lives in a layout, and Herdr's own layouts are read-only: Frost has Herdr use a
      // copy of yours with the blur on. One switch; it lasts across restarts.
      const sw = this.switchEl(prefs.herdr_frost, "herdr-app:frost", async (v) => {
        try { toast(await invoke("set_herdr_frost", { on: v })); }
        catch (e) { sw.checked = !v; toast(String(e), true); }
        sw.disabled = false;
      }, "Frost");
      rows.push(el("label", { class: "row nested" },
        el("div", {}, el("div", { class: "title" }, "Frost"),
          el("div", { class: "sub clamp" }, "Lets the desktop show through, blurred. Herdr then uses a copy of your layout with its blur on (Herdr's own layouts can't be changed); it stays after restarts. Off: back to your layout. Herdr must be open when you switch it")),
        sw));
    }
    if (g.kind === "blurred" && app !== "palette") {
      rows.push(this.sliderRow(`${app}:blur`, "Blur", BLUR_HELP[app], g.blur, 100, locked,
        (v) => save({ blur: v }, `glass blur ${v}`, false)));
    }
    return rows;
  },

  async toggle(name, sw) {
    try {
      const problems = await invoke("set_app", { name, on: sw.checked });
      if (problems.length) toast(problems.join(" · "), true);
      else toast(sw.checked ? `${appLabel(name)}: themed by Palette` : `${appLabel(name)}: back to its own look`);
    } catch (e) {
      sw.checked = !sw.checked;
      toast(String(e), true);
    }
    sw.disabled = false;
    await this.redrawApp(name);
  },

  async setUp(name, btn) {
    btn.disabled = true;
    btn.textContent = "Setting up…";
    await attempt(async () => {
      const problems = await invoke("set_app", { name, on: true });
      toast(problems.length ? problems.join(" · ") : `${appLabel(name)} is now themed by Palette`, problems.length > 0);
    });
    await this.redrawApp(name);
  },
});
