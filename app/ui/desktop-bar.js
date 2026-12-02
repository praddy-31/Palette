// Settings → Bar: the bar at its real size with the empty desktop between the sides folded away
// (desktop-bar-preview.js), a library tray under it (desktop-bar-tray.js), the chosen item's and
// pill's settings between them (desktop-bar-inspector.js), saved bars at the top and the app icons
// (desktop-bar-saved.js). This file has the page, undo, moving pills, the keyboard and the look
// settings. Loaded after desktop.js. Changes wait for Apply, which also updates the saved bar in use
// (the core does that).
"use strict";

Object.assign(desktop, {
  barTab: "items", // items | bar | pills | text
  zoom: "100", // fit | 100 | 150
  trayTab: "presets",
  trayQuery: "",
  presets: null, // { presets, looks }
  live: { values: {}, needs: {} },
  savedBars: [],
  hist: { past: [], future: [], last: null },
  dragPill: null,
  dragKind: null,
  liveTimer: null,

  /** Called by render() once the bar's settings are loaded. */
  async barStart() {
    if (!this.presets) this.presets = await invoke("bar_presets").catch(() => ({ presets: [], looks: [] }));
    this.savedBars = await invoke("bar_saved").catch(() => []);
    this.iconChoices = null; // apps open now: asked again each time the page opens
    // Undo survives leaving the tab, Apply and redraws (a layout could not be
    // undone after the page was drawn again): only a bar changed elsewhere starts a new history.
    const now = JSON.stringify(this.model.bar);
    if (this.hist.last !== now) this.hist = { past: [], future: [], last: now };
    this.fetchLive();
    if (!this.liveTimer) {
      this.liveTimer = setInterval(() => {
        if (settings.tab === "bar" && !document.hidden && this.model.bar) this.fetchLive();
      }, 10000);
    }
  },

  /** The running bar's values and what can't work here; only the preview redraws. */
  liveLatest: SettingsLogic.latest(),

  async fetchLive() {
    const fresh = this.liveLatest();
    try {
      const live = await invoke("bar_live", { settings: this.model.bar });
      if (!fresh()) return;
      this.live = live;
      this.paintPreview();
    } catch { /* the samples stay */ }
  },

  kind(id) { return this.kinds.find((k) => k.id === id) || { id, name: id, what: "" }; },

  // ---------------- undo and redo: every change is a step until Apply

  recordStep() { this.hist = DesktopLogic.record(this.hist, JSON.stringify(this.model.bar)); },

  step(dir) {
    const r = DesktopLogic.stepHistory(this.hist, dir);
    if (!r) return toast(dir === "undo" ? "Nothing to undo" : "Nothing to redo");
    this.hist = r.hist;
    this.model.bar = r.bar;
    this.sel = null;
    this.draw("bar");
  },
  undo() { this.step("undo"); },
  redo() { this.step("redo"); },

  // ---------------- the page

  bar() {
    const t = "bar";
    const m = this.model.bar;
    const tab = (id, label) => el("button", { class: `btn${this.barTab === id ? " on" : ""}`, onclick: () => { this.barTab = id; this.draw(t); } }, label);
    const parts = [
      this.savedRow(),
      this.previewBlock(),
      el("p", { class: "warn dk-fit", hidden: "" }),
      el("div", { class: "dk-tabs" }, el("div", { class: "seg" }, tab("items", "Items"), tab("bar", "Bar"), tab("pills", "Pills"), tab("text", "Text and icons")),
        el("span", { class: "spacer" }),
        el("button", { class: "btn", title: "Undo (⌘Z)", onclick: () => this.undo() }, "↶"),
        el("button", { class: "btn", title: "Redo (⇧⌘Z)", onclick: () => this.redo() }, "↷")),
    ];
    if (this.barTab === "items") {
      const palettePill = m.pills.some((p) => p.items.some((i) => i.kind === "palette"));
      const addSide = (side, label) => btnEl(label, () => { m.pills.push({ side, items: [] }); this.sel = { p: m.pills.length - 1, i: null }; this.changed(t); });
      parts.push(
        el("div", { id: "dk-item" }),
        this.trayBlock(),
        el("div", { class: "actions" }, el("span", { class: "sub" }, "Empty pill:"), addSide("left", "Left"), addSide("center", "Centre"), addSide("right", "Right"),
          el("span", { class: "spacer" }),
          el("label", { class: "dk-inline" }, "Palette's theme pill ", this.paletteToggle(palettePill)),
          palettePill ? el("label", { class: "dk-inline", title: "Scrolling on Palette's pill steps to the next or previous theme. Off: the pill only opens Palette when clicked (also palette fav scroll on|off)" }, "Scroll on it to switch theme ", this.scrollToggle()) : null));
    }
    if (this.barTab === "bar") {
      parts.push(
        settingRow("Ready looks", "Changes how the bar is drawn, never its items, font or colours (palette desktop bar look)", ...this.looks()),
        settingRow("Position", "Top or bottom of every display", this.select(t, "position", [["top", "Top"], ["bottom", "Bottom"]])),
        settingRow("Height", "Points. Match the menu bar: as tall as the Mac's menu bar strip, pills and text to suit", this.num(t, "height", 10, 80),
          btnEl("Match the menu bar", async () => {
            await attempt(async () => {
              this.model.bar = await invoke("bar_match_menu_bar", { settings: this.model.bar });
              this.changed(t);
              this.draw(t);
            });
          })),
        settingRow("Distance from the edge", "Points between the screen's edge and the bar. Windows don't move with it: leave room in Windows → Top gap", this.num(t, "y_offset", -40, 200)),
        settingRow("Side margins", "Space left and right of the bar", this.num(t, "margin", 0, 400)),
        settingRow("Padding", "Space inside the bar's ends", this.num(t, "padding", 0, 100)),
        settingRow("Background", "Behind the whole bar; none shows only the pills", this.colour(t, "background", "None")),
        settingRow("Corner radius", "Rounds the bar's background (0: square)", this.num(t, "corner_radius", 0, 40)),
        settingRow("Blur", "Blurs what's behind the bar's background (0: none)", this.num(t, "blur_radius", 0, 100)));
    }
    if (this.barTab === "pills") {
      parts.push(
        el("p", { class: "note" }, "Every pill, unless it has its own colour (choose a pill on the Items tab)."),
        settingRow("Colour", "A theme colour, so it changes with the theme", this.colour(t, "pill.colour")),
        settingRow("Opacity", "How solid the pills are (100: no wallpaper shows through)", this.slider(t, "pill.opacity", 0, 100, 1, "%")),
        settingRow("Height", "Pills keep this height whatever the text size", this.num(t, "pill.height", 6, 80)),
        settingRow("Corner radius", "Half the pill height gives fully round ends", this.num(t, "pill.corner_radius", 0, 40)),
        settingRow("Border", "Width (0: none) and colour", this.num(t, "pill.border_width", 0, 6), this.colour(t, "pill.border_colour")),
        settingRow("Space between pills", "Points between two pills on the same side", this.num(t, "pill.gap", 0, 60)),
        settingRow("Space inside the ends", "Points between a pill's edge and its first and last item", this.num(t, "pill.edge", 0, 40)));
    }
    if (this.barTab === "text") {
      parts.push(
        settingRow("Font", "A Nerd Font shows the icons. Only the styles the font has are listed", ...this.font()),
        settingRow("Sizes", "Icons and text, points", this.num(t, "icon_size", 6, 40, 0.5), this.num(t, "label_size", 6, 40, 0.5)),
        settingRow("Icon colour", "A theme colour, so it changes with the theme", this.colour(t, "icon_colour")),
        settingRow("Text colour", "A theme colour, so it changes with the theme", this.colour(t, "text_colour")),
        settingRow("Stats refresh", "CPU, memory, network and the rest, every … seconds", this.num(t, "stats_every", 1, 600)),
        ...this.appIcons(t));
    }
    parts.push(this.applyBar(t));
    return parts.concat(this.paintSoon(() => this.paintFit()));
  },

  // ---------------- moving pills

  /** The chosen pill one place left or right; at the end of its side it moves to the next
   *  side (left, centre, right). The core does the moving. */
  movePill(by) {
    this.placePill(this.sel.p, { to: by > 0 ? "next" : "prev" });
  },

  /** Move pill `from` with the core's `Bar::move_pill` (same as `palette desktop bar move`). */
  async placePill(from, where) {
    const keep = this.sel?.p === from ? this.sel.i : null;
    const chosen = this.sel?.p === from;
    await attempt(async () => {
      const [bar, at] = await invoke("bar_move_pill", { settings: this.model.bar, from, to: where.to ?? null, before: where.before ?? null });
      // Only the pills change; keep the same model object, which the page's controls hold.
      this.model.bar.pills = bar.pills;
      this.sel = chosen ? { p: at, i: keep } : this.sel;
      this.changed("bar");
    });
  },

  /** Split, merge or copy a pill, in the core. */
  async pillAction(action, at) {
    await attempt(async () => {
      const [bar, p] = await invoke("bar_pill_action", { settings: this.model.bar, action, pill: this.sel.p, at: at ?? null });
      this.model.bar.pills = bar.pills;
      this.sel = { p, i: null };
      this.changed("bar");
    });
  },

  moveItem(by) {
    const r = DesktopLogic.moveItem(this.model.bar.pills, this.sel, by);
    if (!r) return;
    this.model.bar.pills = r.pills;
    this.sel = r.sel;
    this.changed("bar");
  },

  removeItem() {
    const m = this.model.bar;
    const items = m.pills[this.sel.p].items;
    if (items[this.sel.i]?.kind === "palette") return toast("Turn Palette's theme pill off below instead", true);
    const r = DesktopLogic.removeItem(m.pills, this.sel);
    m.pills = r.pills;
    this.sel = r.sel;
    this.changed("bar");
  },

  workspaceCount() {
    return this.workspaces || 6;
  },

  // ---------------- keyboard, called first by settings-keys.js

  barKey(e) {
    if (settings.tab !== "bar" || !this.model.bar || $("#keys-sheet")) return false;
    const cmd = e.metaKey && !e.ctrlKey && !e.altKey;
    if (cmd && e.key.toLowerCase() === "z") {
      if (keys.busy(e)) return false; // a text box keeps its own undo
      e.preventDefault();
      if (e.shiftKey) this.redo(); else this.undo();
      return true;
    }
    if (e.metaKey || e.ctrlKey || keys.busy(e) || !this.sel || !this.model.bar.pills[this.sel.p]) return false;
    const item = this.sel.i != null;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      const by = e.key === "ArrowRight" ? 1 : -1;
      if (e.altKey || !item) this.movePill(by); else this.moveItem(by);
      e.preventDefault();
      return true;
    }
    if ((e.key === "Backspace" || e.key === "Delete") && item) {
      e.preventDefault();
      this.removeItem();
      return true;
    }
    if (e.key === "Escape" && (document.activeElement === document.body || !document.activeElement)) {
      e.preventDefault();
      this.sel = null;
      this.paintBar();
      return true;
    }
    return false;
  },

  // ---------------- look helpers

  /** Ready looks: buttons on the Bar tab. */
  looks() {
    return (this.presets?.looks || []).map((l) => {
      const b = btnEl(l.name, async () => {
        await attempt(async () => {
          this.model.bar = await invoke("bar_look", { settings: this.model.bar, id: l.id });
          this.changed("bar");
          this.draw("bar");
        });
      });
      b.title = l.what;
      return b;
    });
  },

  /** Pills never grow by themselves: say so when the text won't fit them, or a pill is
   *  taller than the bar (SketchyBar cuts it off). Text needs about 1.3 × its size, plus room. */
  paintFit() {
    const m = this.model.bar;
    if (!m) return;
    const msgs = DesktopLogic.fitMessages(m);
    document.querySelectorAll(".dk-fit").forEach((p) => {
      p.textContent = msgs.join(" ");
      p.hidden = !msgs.length;
    });
  },

  /** Installed families (Nerd Fonts first) and the chosen one's real styles. */
  font() {
    const m = this.model.bar;
    const family = el("select", { class: "select dk-font" }, el("option", { value: m.font }, m.font));
    const style = el("select", { class: "select" }, el("option", { value: m.font_style }, m.font_style));
    // `edited`: the person changed the family. Drawing alone only reports a change when the style had to move.
    const styles = async (edited) => {
      const have = await invoke("font_styles", { family: m.font }).catch(() => []);
      const was = m.font_style;
      m.font_style = DesktopLogic.fontStyle(have, was);
      const opts = have.length ? have : [m.font_style];
      style.replaceChildren(...opts.map((v) => el("option", { value: v, selected: v === m.font_style }, v)));
      if (!have.length) style.title = `${m.font} isn't installed`;
      if (edited || m.font_style !== was) this.changed("bar");
    };
    invoke("font_families").then((all) => {
      const nerd = all.filter((f) => /nerd/i.test(f)), rest = all.filter((f) => !/nerd/i.test(f));
      const group = (label, fs) => el("optgroup", { label }, ...fs.map((f) => el("option", { value: f, selected: f === m.font }, f)));
      const missing = all.includes(m.font) ? [] : [el("option", { value: m.font, selected: "" }, `${m.font} (not installed)`)];
      family.replaceChildren(...missing, ...(nerd.length ? [group("Nerd Fonts (with icons)", nerd)] : []), group("Other fonts", rest));
    }).catch(() => {});
    family.onchange = () => { m.font = family.value; styles(true); };
    style.onchange = () => { m.font_style = style.value; this.changed("bar"); };
    styles();
    return [family, style];
  },

  text(tool, path) {
    const input = el("input", { class: "search dk-text", type: "text", value: this.get(tool, path), spellcheck: "false" });
    input.addEventListener("change", () => this.put(tool, path, input.value.trim()));
    return input;
  },

  paletteToggle(on) {
    const c = el("input", { type: "checkbox", class: "switch" });
    c.checked = on;
    c.onchange = () => {
      const m = this.model.bar;
      const first = m.pills.findIndex((p) => p.side === "right");
      const pill = { side: "right", items: [{ kind: "palette" }] };
      if (c.checked) first < 0 ? m.pills.push(pill) : m.pills.splice(first, 0, pill);
      else m.pills = m.pills.filter((p) => !p.items.some((i) => i.kind === "palette"));
      this.sel = null;
      this.changed("bar");
      this.draw("bar");
    };
    return c;
  },

  /** The pill's scroll switch: a Palette setting (`settings.toml`), not part of the bar's
   *  model, so it saves at once instead of with the bar. */
  scrollToggle() {
    const c = el("input", { type: "checkbox", class: "switch", "aria-label": "Scroll on Palette's pill to switch theme" });
    invoke("prefs").then((p) => { c.checked = p.bar_scroll; }).catch(() => {});
    c.onchange = async () => {
      await attempt(async () => {
        c.checked = await invoke("set_bar_scroll", { on: c.checked });
        toast(c.checked ? "Scroll on the bar pill switches theme" : "The bar pill only opens Palette now");
      });
    };
    return c;
  },
});

// A saved bar chosen from the menu bar icon (Bars) or by Schedule: show it.
listen("bar-changed", () => { if (settings.tab === "bar") desktop.render("bar"); });
