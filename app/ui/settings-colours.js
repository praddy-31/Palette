// Settings → Colours: a theme's colours, edited on top of its own (`edits.toml`).
"use strict";

Object.assign(settings, {
  // ---------------- colours
  coTheme: null,
  co: null, // the sheet: colours, verdict, issues
  coSaves: SettingsLogic.keyedTimers(600), // a drag's save, per colour

  async renderColours(name) {
    // `colours:<name>` (from a picker badge) or the page: keep the last choice.
    if (!themes.length) await load();
    if (name) this.coTheme = name;
    if (!this.coTheme || !themes.some((t) => t.name === this.coTheme && !t.invalid)) {
      this.coTheme = themes.find((t) => t.current)?.name || themes.find((t) => !t.invalid)?.name;
    }
    $("#co-theme").replaceChildren(...themes.filter((t) => !t.invalid).map((t) => {
      const o = el("option", { value: t.name }, `${t.name}${t.current ? " (active)" : ""}`);
      if (t.name === this.coTheme) o.selected = true;
      return o;
    }));
    await this.coFetch();
    this.coGrid();
  },

  coLatest: SettingsLogic.latest(),

  async coFetch() {
    const fresh = this.coLatest();
    let sheet;
    try { sheet = await invoke("colour_sheet", { name: this.coTheme }); }
    catch (e) { if (fresh()) $("#co-check").replaceChildren(errorCallout(e, () => this.coFetch())); return; }
    if (!fresh()) return;
    this.co = sheet;
    this.coPaint();
  },

  /** A colour by key, as shown now (with unsaved picks). */
  coGet(key) { return this.co.colours.find((c) => c.key === key)?.value; },

  /** Everything but the grid (so an open colour panel keeps its swatch). */
  coPaint() {
    const s = this.co;
    const t = themes.find((x) => x.name === s.theme);
    const edited = s.colours.filter((c) => c.value !== c.original).length;
    $("#co-sub").textContent = `${s.mode} · ${edited ? `${edited} colour${edited === 1 ? "" : "s"} changed by you` : "as its author made it"}${t?.current ? " · active, apps update as you edit" : ""}`;
    $("#co-reset").disabled = !edited;
    this.coPreview();
    const chip = (fg, on, label = "Aa") => el("span", { class: "co-chip", style: { color: fg, background: on } }, label);
    const box = $("#co-check");
    const fixes = this.coFixes(chip);
    if (!s.issues.length) {
      return box.replaceChildren(...fixes, el("div", { class: "row" },
        el("div", {}, el("div", { class: "title" }, el("span", { class: "ic ok", "data-icon": "circle-check" }), " Everything is readable"),
          el("div", { class: "sub" }, s.verdict.replace(`${s.theme}: `, "")))));
    }
    const all = btnEl("Apply all suggestions", () => this.coEdit({ how: "fix" }), "btn primary");
    const rows = s.issues.map((i) => el("div", { class: "row co-issue" },
      chip(i.fg_hex, i.bg_hex),
      el("div", {},
        el("div", { class: "title" }, `${LABEL[i.fg] || i.fg} on ${(LABEL[i.bg] || i.bg).toLowerCase()}: ${i.ratio.toFixed(1)}:1, needs ${i.min}`),
        el("div", { class: "sub" }, `${i.used_for}${i.applied ? ". Palette already lifts it where it can" : ""}`)),
      el("span", { class: "co-arrow" }, "→"),
      i.key === i.bg ? chip(i.fg_hex, i.suggested) : chip(i.suggested, i.bg_hex),
      el("code", {}, i.key === i.fg ? i.suggested : `${LABEL[i.key] || i.key} ${i.suggested}`),
      btnEl("Apply", () => this.coEdit({ how: "set", colours: [[i.key, i.suggested]] }))));
    const covered = new Set(s.fixed.map((f) => f.key));
    for (const [n, i] of s.issues.entries()) {
      if (covered.has(i.key) || covered.has(i.fg) || covered.has(i.bg)) {
        rows[n].querySelector(".sub").append(" · Palette's fix covers this when the theme is used");
      }
    }
    box.replaceChildren(
      ...fixes,
      el("div", { class: "row" },
        el("div", {}, el("div", { class: "title" }, `In the theme's own colours: ${s.verdict.replace(`${s.theme}: `, "")}`),
          el("div", { class: "sub" }, "Each suggestion keeps the colour's hue and only makes it lighter or darker until it reads well")),
        all),
      ...rows);
  },

  /** Palette's readability fixes: level, this theme left original, what they change. */
  coFixes(chip) {
    const s = this.co;
    const level = el("select", { class: "field select", "aria-label": "Readability fixes", onchange: (e) => this.coReadability({ level: e.target.value }) },
      ...[["off", "Off"], ["minimal", "Minimal"], ["strong", "Strong"]].map(([v, l]) =>
        el("option", { value: v, selected: v === s.level }, l)));
    const original = el("input", { type: "checkbox", class: "switch", checked: s.original, "aria-label": `Original colours for ${s.theme}`,
      onchange: (e) => this.coReadability({ original: e.target.checked }) });
    const out = [
      el("div", { class: "row" },
        el("div", {}, el("div", { class: "title" }, "Readability fixes"),
          el("div", { class: "sub" }, "When a theme is used, Palette fixes colours that are hard to read or see, lighter or darker only, never one you changed. Minimal fixes what's broken; Strong aims for WCAG AA. For every theme")),
        level),
      el("label", { class: "row" },
        el("div", {}, el("div", { class: "title" }, `Original colours for ${s.theme}`),
          el("div", { class: "sub" }, "Use this theme exactly as its author made it, without Palette's fixes")),
        original),
    ];
    if (s.fixed.length) {
      out.push(el("div", { class: "sub co-fixed-head" }, `What Palette changes when ${s.theme} is used:`),
        ...s.fixed.map((f) => {
          // A surface shows text on it; a text colour shows itself on the background.
          const surface = f.key.includes("background") || f.key === "selection";
          const sample = (hex) => surface ? chip(this.coGet("bright_foreground"), hex) : chip(hex, this.coGet("background"));
          return el("div", { class: "row co-issue" },
          sample(f.from),
          el("span", { class: "co-arrow" }, "→"),
          sample(f.to),
          el("div", {}, el("div", { class: "title" }, LABEL[f.key] || f.key),
            el("div", { class: "sub" }, f.why)));
        }));
    } else if (s.level !== "off" && !s.original) {
      out.push(el("div", { class: "sub co-fixed-head" }, `Nothing to fix in ${s.theme}.`));
    }
    // Glass lift: see-through apps' text, lifted over the wallpaper this theme shows.
    for (const [app, lines] of s.glass || []) {
      out.push(el("div", { class: "sub co-fixed-head" }, `On glass in ${app} (over this theme's wallpaper):`),
        ...lines.map((l) => el("div", { class: "sub co-glass" }, l)));
    }
    // Selections: the colour each kind of app really selects in, after fixes and edits.
    if (s.selections?.length) {
      out.push(el("div", { class: "sub co-fixed-head" }, `What each app selects in with ${s.theme}:`),
        ...s.selections.map((u) => el("div", { class: "row co-app" },
          chip(u.text, u.hex),
          el("div", {}, el("div", { class: "title" }, `${u.what} · ${u.hex}`),
            el("div", { class: "sub" }, `${u.apps}${u.key === "selection" ? "" : ` · from ${LABEL[u.key] || u.key}`}`)))));
    }
    // Per app: what each kind of app draws with these colours.
    if (s.apps?.length) {
      out.push(el("div", { class: "sub co-fixed-head" }, `How ${s.theme} works in each kind of app:`),
        ...s.apps.map((a) => el("div", { class: "row co-app" },
          el("span", { class: `co-grade ${a.grade}` }, a.grade),
          el("div", {}, el("div", { class: "title" }, a.app),
            el("div", { class: "sub" }, a.why.length ? a.why.join("; ") : "everything reads")))));
    }
    return out;
  },

  async coReadability(args) {
    await attempt(async () => {
      await invoke("set_readability", { name: this.coTheme, ...args });
      await load();
      await this.coFetch();
    });
  },

  /** A small editor and terminal, painted with the colours as they stand. */
  coPreview() {
    const c = Object.fromEntries(this.co.colours.map((x) => [x.key, x.value]));
    // What apps get: Palette's fixes on top (they never touch a colour you edited).
    if ($("#co-withfix").checked) for (const f of this.co.fixed) c[f.key] = f.to;
    const span = (key, text, extra = {}) => el("span", { style: { color: c[key], ...extra } }, text);
    const line = (n, ...parts) => el("div", { class: "ln" }, el("i", { style: { color: c.dark_foreground } }, n), ...parts);
    $("#co-preview").replaceChildren(
      el("div", { class: "co-tabs", style: { background: c.darker_background } },
        el("span", { style: { background: c.background, color: c.foreground, borderTop: `2px solid ${c.accent}` } }, "main.rs"),
        el("span", { style: { background: c.lighter_background, color: c.dark_foreground } }, "notes.md")),
      el("div", { class: "co-code", style: { background: c.background, color: c.foreground } },
        line("1", span("muted", "// colours from your theme")),
        line("2", span("magenta", "fn "), span("blue", "main"), "() {"),
        line("3", "    ", span("magenta", "let "), "name = ", span("green", "\"palette\""), ";"),
        el("div", { class: "ln", style: { background: c.editor_selection || c.selection } },
          el("i", { style: { color: c.dark_foreground } }, "4"),
          span("bright_foreground", "    selected line, "), span("yellow", "42"), span("bright_foreground", " items")),
        line("5", "    ", span("cyan", "println!"), "(", span("orange", "\"{name}\""), ");"),
        line("6", "}"),
        el("div", { class: "co-term", style: { background: c.dark_background } },
          span("accent", "~/palette "), span("magenta", "main "), span("green", "❯ "), "cargo ",
          span("bright_foreground", "test", { background: c.selection }),
          el("br"), span("red", "error"), ": one failed  ", span("yellow", "warning"), ": unused  ", span("green", "ok"), span("muted", "  (2 ignored)"),
          el("br"), ...["red", "yellow", "green", "cyan", "blue", "magenta"].map((k) => span(k, "■ ")),
          ...["bright_red", "bright_yellow", "bright_green", "bright_cyan", "bright_blue", "bright_magenta"].map((k) => span(k, "■ ")))));
  },

  coGrid() {
    const parts = [];
    for (const [title, keys] of SettingsLogic.COLOUR_GROUPS) {
      parts.push(el("h3", {}, title));
      parts.push(el("div", { class: "co-grid" }, ...keys.filter((k) => this.coGet(k)).map((k) => this.coSwatch(k))));
    }
    $("#co-grid").replaceChildren(...parts);
  },

  coSwatch(key) {
    // Looked up each time: every save fetches a fresh sheet.
    const now = () => this.co.colours.find((c) => c.key === key);
    const sw = now();
    const name = LABEL[key] || key;
    const pick = el("input", { type: "color", value: sw.value, title: "Open the colour wheel", "aria-label": `${name}: colour wheel` });
    const hex = el("input", { class: "field co-hex", type: "text", value: sw.value, spellcheck: "false", maxlength: "7", "aria-label": `${name}: hex code` });
    const reset = el("button", { class: "icon-btn sm co-undo", title: `Back to the original, ${sw.original}`, "aria-label": `${name}: back to the original` },
      el("span", { class: "ic", "data-icon": "rotate-ccw", "data-size": "14" }));
    const item = el("div", { class: `co-sw${sw.value !== sw.original ? " edited" : ""}`, "data-key": key },
      pick,
      el("div", { class: "co-name" }, el("div", { class: "title" }, name), el("div", { class: "sub" }, key)),
      hex, reset);
    const local = (v) => {
      now().value = v;
      pick.value = v;
      hex.value = v;
      item.classList.toggle("edited", v !== sw.original);
      this.coPreview();
    };
    // While the colour panel is open, `input` fires as you drag: paint the
    // preview at once and save when you pause, so apps reload once, not per pixel.
    pick.addEventListener("input", () => {
      local(pick.value);
      const name = this.coTheme; // the page may show another theme by then
      this.coSaves.later(key, () => this.coEdit({ how: "set", colours: [[key, pick.value]], name }, false));
    });
    hex.addEventListener("change", () => {
      let v = hex.value.trim().toLowerCase();
      if (/^[0-9a-f]{6}$/.test(v)) v = `#${v}`;
      if (!/^#[0-9a-f]{6}$/.test(v)) {
        hex.value = now().value;
        hex.setAttribute("aria-invalid", "true");
        setTimeout(() => hex.removeAttribute("aria-invalid"), 2500);
        return toast(`Type a colour as six hex digits after #, like ${sw.original}`, true);
      }
      local(v);
      this.coSaves.cancel(key);
      this.coEdit({ how: "set", colours: [[key, v]] }, false);
    });
    reset.onclick = () => { local(sw.original); this.coSaves.cancel(key); this.coEdit({ how: "reset", key }, false); };
    return item;
  },

  /** Save a change, then refresh the report (and the grid, unless the
   *  change came from it: rebuilding would close an open colour panel). */
  async coEdit(args, regrid = true) {
    if (!args.colours && !args.key) this.coSaves.cancel(); // fix or reset of the whole theme replaces every pending pick
    await attempt(async () => {
      const [changed, problems] = await invoke("edit_colours", { name: this.coTheme, ...args });
      if (problems.length) toast(problems.join(" · "), true);
      else if (args.how === "fix") toast(`${changed.length} colour${changed.length === 1 ? "" : "s"} adjusted`);
      else if (args.how === "reset" && !args.key) toast(`${this.coTheme} is back to its original colours`);
    });
    await load(); // the picker's badges and this window's own colours
    await this.coFetch();
    // A change from a swatch only touched that key, and the swatch already
    // shows it (maybe a newer pick, mid-drag): leave the grid alone.
    if (regrid) this.coGrid();
  },
});

$("#co-withfix").onchange = () => settings.co && settings.coPreview();
