// What Settings' desktop pages share (`palette desktop` in the terminal): loading, the header,
// Apply, the row builders. Each page adds its methods to `desktop` from its own file: desktop-borders.js,
// desktop-windows.js, desktop-prompt.js, desktop-macos.js and desktop-bar*.js. Loaded after shared.js
// and settings.js and uses their helpers (el, $, toast, invoke, themes, armed).
"use strict";

const COLOUR_KEYS = SettingsLogic.COLOUR_MENU;

const desktop = {
  status: {}, // tool -> DesktopStatus
  model: {}, // tool -> settings being edited
  saved: {}, // tool -> JSON of the saved settings
  sending: {}, // tool -> the save that is running
  kinds: [],
  apps: null, // running apps, fetched once per page
  sel: null, // bar: { p, i } of the selected item
  drag: null,
  timer: null,

  async render(tool) {
    const box = $(`#dk-${tool}`);
    try {
      this.status[tool] = await invoke("desktop_status", { name: tool });
      this.model[tool] = DesktopLogic.withDefaults(tool, await invoke("desktop_get", { name: tool }));
      this.saved[tool] = JSON.stringify(this.model[tool]);
      if (tool === "bar" && !this.kinds.length) this.kinds = await invoke("bar_kinds");
      if (tool === "prompt" && !this.promptMeta) this.promptMeta = await invoke("prompt_meta");
      // The bar shows AeroSpace's workspaces (set in Windows).
      if (tool === "bar") this.workspaces = (await invoke("desktop_get", { name: "windows" }).catch(() => null))?.workspaces || 6;
      if (tool === "bar") await this.barStart(); // desktop-bar.js
    } catch (e) {
      return box.replaceChildren(el("div", { class: "empty" }, String(e)));
    }
    this.sel = null;
    this.draw(tool);
  },

  draw(tool) {
    const parts = [this.header(tool)];
    if (this.status[tool].installed || this.status[tool].managed) {
      parts.push(...{ bar: () => this.bar(), windows: () => this.windows(), borders: () => this.borders(), prompt: () => this.prompt() }[tool]());
    }
    const box = $(`#dk-${tool}`);
    box.classList.toggle("dk-locked", !this.status[tool].managed);
    box.replaceChildren(...parts);
  },

  // ---------------- shared

  header(tool) {
    const s = this.status[tool];
    const file = s.files[0]?.replace(/^\/Users\/[^/]+/, "~") || "";
    if (!s.installed && !s.managed) {
      return el("div", { class: "row dk-head" },
        el("div", {}, el("div", { class: "title" }, `${s.app} isn't installed`),
          el("div", { class: "sub" }, "Get it in Get the tools; this page works once it's there.")),
        btnEl("Get the tools", () => settings.show("tools")));
    }
    if (!s.managed) {
      const go = btnEl(`Let Palette manage ${s.app}`, async () => {
        go.disabled = true;
        await attempt(async () => {
          const r = await invoke("desktop_own", { name: tool, manage: true });
          this.report(r, `Palette now manages ${s.app}. Your file is kept as the original.`);
        });
        this.render(tool);
      }, "btn primary");
      return el("div", { class: "row dk-head callout" },
        el("div", {},
          el("div", { class: "title" }, "These are your settings, as Palette read them"),
          el("div", { class: "sub" }, `To change them here, Palette takes over ${file}: it keeps your file as the original first, and Give it back restores it.`)),
        go);
    }
    const back = btnEl("Give it back", async () => {
      if (!armed(back, "Click again: restore your file")) return;
      await attempt(async () => {
        const r = await invoke("desktop_own", { name: tool, manage: false });
        this.report(r, `${s.app} is back on your own file`);
      });
      this.render(tool);
    }, "btn danger");
    return el("div", { class: "row dk-head" },
      el("div", {},
        el("div", { class: "title" }, `Palette manages ${file}`),
        el("div", { class: "sub" }, "A backup is made before every change: the last 5, plus your original (Give it back).")),
      this.history(tool), back);
  },

  /** Go back to the settings before one of the last changes. */
  history(tool) {
    const list = this.status[tool].history || [];
    if (!list.length) return null;
    const pick = el("select", { class: "select", title: "Each is how it was before a change" },
      el("option", { value: "" }, "Go back to…"),
      ...list.map((name, i) => el("option", { value: name }, `${i === 0 ? "Before the last change" : "Before the change at"} · ${DesktopLogic.backupWhen(name)}`)));
    pick.onchange = async () => {
      if (!pick.value) return;
      await attempt(async () => {
        const r = await invoke("desktop_restore", { name: tool, backup: pick.value });
        this.report(r, "Back to how it was. This can be undone the same way.");
      });
      this.render(tool);
    };
    return pick;
  },

  report(r, ok) {
    if (r.warnings.length) toast(r.warnings.join("\n"), false, 9000);
    else if (r.failed) toast(`Saved, but ${r.reload}`, true);
    else if (ok) toast(ok); // borders apply as you go: the borders are the message
  },

  /** Read and write `a.b.c` in a model. */
  get(tool, path) { return path.split(".").reduce((o, k) => o?.[k], this.model[tool]); },
  put(tool, path, value) {
    const keys = path.split(".");
    const last = keys.pop();
    keys.reduce((o, k) => o[k], this.model[tool])[last] = value;
    this.changed(tool);
  },

  dirty(tool) { return DesktopLogic.isDirty(this, tool); },

  /** Borders apply as you go; the bar and windows wait for Apply. */
  changed(tool) {
    if (tool === "borders") {
      this.paintBorders();
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.apply("borders"), 450);
      return;
    }
    if (tool === "bar") { this.recordStep(); this.paintBar(); this.paintFit(); }
    if (tool === "prompt") this.previewSoon();
    const bar = document.querySelector(`#dk-${tool} .dk-apply`);
    if (bar) bar.hidden = !this.dirty(tool);
  },

  async apply(tool) {
    if (!this.dirty(tool)) return;
    const btn = document.querySelector(`#dk-${tool} .dk-apply .primary`);
    if (btn) btn.disabled = true;
    await attempt(async () => {
      const r = await DesktopLogic.save(this, tool, (settings) => invoke("desktop_set", { name: tool, settings }));
      if (r) {
        if (tool === "bar") this.paintSaved?.();
        this.report(r, tool === "borders" ? "" : "Applied");
        this.status[tool] = await invoke("desktop_status", { name: tool });
        // The header lists the backups: a change made one and may have trimmed one.
        document.querySelector(`#dk-${tool} .dk-head`)?.replaceWith(this.header(tool));
      }
    });
    if (btn) btn.disabled = false;
    const bar = document.querySelector(`#dk-${tool} .dk-apply`);
    if (bar) bar.hidden = !this.dirty(tool);
  },

  applyBar(tool) {
    const revert = btnEl(tool === "bar" ? "Revert" : "Undo changes", () => { this.model[tool] = JSON.parse(this.saved[tool]); this.sel = null; if (tool === "bar") this.recordStep(); this.draw(tool); });
    // A redraw (block colour, module chips) builds a new bar: it must still show unsaved changes.
    return el("div", { class: "dk-apply", ...(this.dirty(tool) ? {} : { hidden: "" }) },
      el("span", {}, "Unsaved changes"), revert, btnEl("Apply", () => this.apply(tool), "btn primary"));
  },

  num(tool, path, min, max, step = 1) {
    const input = el("input", { class: "search dk-num", type: "number", min, max, step, value: this.get(tool, path) });
    input.addEventListener("change", () => {
      const v = Number(input.value);
      if (!Number.isFinite(v) || v < min || v > max) { input.value = this.get(tool, path); return toast(`From ${min} to ${max}`, true); }
      this.put(tool, path, v);
    });
    return input;
  },

  slider(tool, path, min, max, step = 1, unit = "") {
    const out = el("span", { class: "dk-val" }, `${this.get(tool, path)}${unit}`);
    const input = el("input", { type: "range", min, max, step, value: this.get(tool, path) });
    input.addEventListener("input", () => { out.textContent = `${input.value}${unit}`; this.put(tool, path, Number(input.value)); });
    return el("span", { class: "dk-slider" }, input, out);
  },

  select(tool, path, options) {
    const s = el("select", { class: "select" }, ...options.map(([v, label]) => {
      const o = el("option", { value: v }, label);
      if (v === this.get(tool, path)) o.selected = true;
      return o;
    }));
    s.onchange = () => this.put(tool, path, s.value);
    return s;
  },

  toggle(tool, path) {
    const c = el("input", { type: "checkbox", class: "switch" });
    c.checked = !!this.get(tool, path);
    c.onchange = () => this.put(tool, path, c.checked);
    return c;
  },

  /** A theme colour by name, with a swatch of the active theme's. */
  colour(tool, path, none) {
    const c = activeColours();
    const swatch = el("i", { class: "dk-swatch" });
    const paint = () => (swatch.style.background = c[this.get(tool, path)] || "transparent");
    const opts = COLOUR_KEYS.map((k) => [k, LABEL[k] || k]);
    const s = this.select(tool, path, none ? [["", none], ...opts] : opts);
    s.addEventListener("change", paint);
    paint();
    return el("span", { class: "dk-colour" }, swatch, s);
  },

  async runningApps() {
    this.apps ||= invoke("running_apps").catch(() => []);
    return this.apps;
  },

  /** A menu of running apps, filled now and again each time Settings comes back to the front
   *  (apps start and quit while it stays open). `options(apps)` gives
   *  [value, label] pairs; the first is the one selected. */
  appMenu(select, options) {
    select.dataset.apps = "";
    select.refill = async () => {
      const apps = await this.runningApps();
      select.replaceChildren(...options(apps).map(([v, l], i) => el("option", { value: v, selected: i === 0 }, l)));
    };
    select.refill();
    return select;
  },

  /** Settings is in front again: ask for the running apps afresh and refill the menus on show. */
  freshApps() {
    this.apps = null;
    for (const s of document.querySelectorAll("select[data-apps]")) s.refill?.();
  },

  /** Paint previews after the elements are in the page. */
  paintSoon(also) {
    setTimeout(() => { this.paintBorders(); this.paintBar(); also?.(); });
    return [];
  },
};

/** The active theme's colours, by key. */
function activeColours() {
  return (themes.find((t) => t.current && !t.invalid) || themes.find((t) => !t.invalid))?.colors || {};
}
