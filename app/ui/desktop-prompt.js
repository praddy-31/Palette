// Settings → Prompt (Starship).
"use strict";

Object.assign(desktop, {
  prLatest: SettingsLogic.latest(),

  prompt() {
    const t = "prompt";
    const m = this.model.prompt;
    const presets = el("select", { class: "select" }, el("option", { value: "" }, "Start from a preset…"));
    invoke("prompt_presets").then((list) => presets.append(...list.map((p) => el("option", { value: p }, p))));
    const use = btnEl("Use it", async () => {
      if (!presets.value) return toast("Pick a preset first", true);
      if (!armed(use, "Click again: it replaces your starship.toml (kept as a backup)")) return;
      await attempt(async () => {
        const r = await invoke("prompt_preset", { name: presets.value });
        this.report(r, `Your prompt is now ${presets.value}, in the theme's colours`);
      });
      this.render(t);
    });
    const blocks = el("div", { class: "pr-blocks" }, ...m.blocks.map((b, i) => this.promptBlock(b, i)));
    const add = btnEl("New block", () => { m.blocks.push({ colour: "lighter_background", text: "foreground", modules: [] }); this.changed(t); this.draw(t); });
    return [
      el("div", { class: "pr-preview", id: "pr-preview" }, el("span", { class: "sub" }, "Drawing the prompt…")),
      el("p", { class: "note" }, "The real prompt in your home folder, after a 4 s command. Git and languages show inside a project."),
      el("div", { class: "actions" }, presets, use),
      el("h2", {}, "Look"),
      settingRow("Between blocks", null, this.select(t, "shape", [["arrow", "Arrows"], ["round", "Rounded"], ["slant", "Slants"], ["flat", "Touching"], ["plain", "Plain text, no blocks"]])),
      settingRow("Left end", null, this.select(t, "start", [["fade", "Fade in ░▒▓"], ["round", "Rounded"], ["arrow", "Arrow"], ["none", "Square"]])),
      settingRow("Type on a new line", "The ❯ goes on a line of its own", this.toggle(t, "second_line")),
      settingRow("Blank line between prompts", null, this.toggle(t, "add_newline")),
      settingRow("Language versions", "rust 1.90 rather than just the logo", this.toggle(t, "versions")),
      el("h2", {}, "Blocks"),
      el("p", { class: "note" }, "Drag modules between blocks; click one for its options. A block's colour is its background; the text colour is fixed per theme if it would be unreadable."),
      blocks, el("div", { class: "actions" }, add),
      el("div", { id: "pr-opts" }),
      el("h2", {}, "Prompt sign"),
      this.promptSign(),
      this.applyBar(t),
    ].concat(this.paintSoon(() => { this.previewSoon(0); this.paintPromptOpts(); }));
  },

  promptBlock(b, bi) {
    const t = "prompt";
    const m = this.model.prompt;
    const c = activeColours();
    const pick = (key) => {
      const s = el("select", { class: "select", title: key === "colour" ? "Background" : "Text" },
        ...(COLOUR_KEYS.includes(b[key]) ? [] : [el("option", { value: b[key] }, b[key])]),
        ...COLOUR_KEYS.map((k) => { const o = el("option", { value: k }, LABEL[k] || k); if (k === b[key]) o.selected = true; return o; }));
      s.onchange = () => { b[key] = s.value; this.changed(t); this.draw(t); };
      return s;
    };
    const name = (id) => this.promptMeta?.modules.find((x) => x.id === id)?.name || id;
    const chips = b.modules.map((id, i) => {
      const sel = this.promptSel === id;
      const chip = el("span", { class: `dk-it${sel ? " sel" : ""}`, draggable: "true", style: { color: c[b.text] || b.text },
        onclick: () => { this.promptSel = id; this.draw(t); } }, name(id),
        el("button", { class: "link", title: "Take out", onclick: (e) => { e.stopPropagation(); b.modules.splice(i, 1); this.changed(t); this.draw(t); } }, "×"));
      chip.addEventListener("dragstart", (e) => { this.drag = { b: bi, i }; e.dataTransfer.setData("text/plain", id); });
      chip.addEventListener("dragover", (e) => { e.preventDefault(); e.stopPropagation(); });
      chip.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); this.promptDrop(bi, i); });
      return chip;
    });
    const box = el("div", { class: "pr-block", style: { background: c[b.colour] || b.colour } }, ...chips,
      el("button", { class: "dk-add", title: "Add a module", onclick: (e) => { e.stopPropagation(); this.promptMenu(bi, e.currentTarget); } }, "+"));
    box.addEventListener("dragover", (e) => e.preventDefault());
    box.addEventListener("drop", (e) => { e.preventDefault(); this.promptDrop(bi, b.modules.length); });
    const move = (by) => {
      const j = bi + by;
      if (j < 0 || j >= m.blocks.length) return;
      [m.blocks[bi], m.blocks[j]] = [m.blocks[j], m.blocks[bi]];
      this.changed(t); this.draw(t);
    };
    return el("div", { class: "pr-row" }, box,
      el("div", { class: "pr-tools" }, pick("colour"), pick("text"),
        btnEl("▲", () => move(-1)), btnEl("▼", () => move(1)),
        btnEl("×", () => { m.blocks.splice(bi, 1); this.changed(t); this.draw(t); })));
  },

  promptDrop(bi, i) {
    const d = this.drag;
    this.drag = null;
    if (!d || d.b === undefined) return;
    this.model.prompt.blocks = DesktopLogic.moveModule(this.model.prompt.blocks, d, bi, i);
    this.changed("prompt");
    this.draw("prompt");
  },

  promptMenu(bi, anchor) {
    const m = this.model.prompt;
    const used = new Set(m.blocks.flatMap((b) => b.modules));
    const groups = [["Where you are", (x) => !x.language && !["time", "cmd_duration", "jobs", "memory_usage", "battery", "status"].includes(x.id)],
      ["Languages", (x) => x.language], ["Status", (x) => ["time", "cmd_duration", "jobs", "memory_usage", "battery", "status"].includes(x.id)]];
    const menu = el("div", { class: "dk-menu" }, ...groups.flatMap(([title, f]) => {
      const ms = this.promptMeta.modules.filter((x) => f(x) && !used.has(x.id));
      if (!ms.length) return [];
      return [el("div", { class: "dk-menu-h" }, title), ...ms.map((x) => el("button", {
        class: "dk-menu-i", title: x.what,
        onclick: () => { m.blocks[bi].modules.push(x.id); this.promptSel = x.id; menu.remove(); this.changed("prompt"); this.draw("prompt"); },
      }, x.name))];
    }));
    document.querySelector(".dk-menu")?.remove();
    anchor.after(menu);
    setTimeout(() => document.addEventListener("click", () => menu.remove(), { once: true }));
  },

  /** The sign you type after: click one, or type your own. Green after a command
   *  worked, red after one failed: the theme's own green and red (Palette's Starship palette).
   *  Written as Starship's `[sign](bold green)`; its special characters are escaped. */
  promptSign() {
    const m = this.model.prompt;
    const SIGNS = ["❯", "➜", "λ", "›", "$", "▶", "→", "%", "#"];
    const opts = () => m.options.character || {};
    const now = DesktopLogic.signShown(opts().success_symbol);
    const set = (sign) => {
      m.options.character = m.options.character || {};
      if (!sign) {
        delete m.options.character.success_symbol;
        delete m.options.character.error_symbol;
      } else {
        m.options.character.success_symbol = DesktopLogic.signStyled(sign, "green");
        m.options.character.error_symbol = DesktopLogic.signStyled(sign, "red");
      }
      this.changed("prompt");
      this.draw("prompt");
    };
    const pick = (sign, label = sign) => el("button", {
      class: `btn${(sign || "") === now ? " on" : ""}`, title: sign ? `Use ${sign}` : "Starship's own sign (❯)",
      onclick: () => set(sign),
    }, label);
    const own = el("input", { class: "search dk-text", type: "text", value: SIGNS.includes(now) ? "" : now, placeholder: "Your own, e.g. >>", spellcheck: "false" });
    own.onchange = () => set(own.value.trim());
    return el("div", {},
      settingRow("Sign", "Green after a command worked, red after one failed: the theme's own green and red",
        el("div", { class: "seg" }, ...SIGNS.map((x) => pick(x)), pick("", "Default"))),
      settingRow("Your own", "Any text instead; the colours still follow the theme", own));
  },

  promptOptions(module) {
    const m = this.model.prompt;
    const opts = (this.promptMeta?.options || []).filter((o) => o.module === module);
    return opts.map((o) => {
      const cur = m.options[module]?.[o.key];
      const set = (v) => {
        m.options[module] = m.options[module] || {};
        if (v === "" || v === null) delete m.options[module][o.key];
        else m.options[module][o.key] = v;
        this.changed("prompt");
      };
      let input;
      if (o.kind === "bool") {
        input = el("input", { type: "checkbox", class: "switch" });
        input.checked = !!cur;
        input.onchange = () => set(input.checked);
      } else {
        input = el("input", { class: `search ${o.kind === "int" ? "dk-num" : "dk-text"}`, type: o.kind === "int" ? "number" : "text", value: cur ?? "", placeholder: "Starship's default", spellcheck: "false" });
        input.onchange = () => set(o.kind === "int" ? (input.value === "" ? "" : Number(input.value)) : input.value);
      }
      return settingRow(o.label, null, input);
    });
  },

  paintPromptOpts() {
    const box = $("#pr-opts");
    if (!box) return;
    const id = this.promptSel;
    const meta = this.promptMeta?.modules.find((x) => x.id === id);
    if (!id || !this.model.prompt.blocks.some((b) => b.modules.includes(id))) {
      return box.replaceChildren(el("p", { class: "note" }, "Click a module for its options."));
    }
    const rows = this.promptOptions(id);
    box.replaceChildren(el("div", { class: "dk-item" },
      el("div", { class: "dk-item-h" }, el("b", {}, meta?.name || id), el("span", { class: "sub" }, meta?.what || "Yours: Palette places it but keeps its own style")),
      ...(rows.length ? rows : [el("p", { class: "note" }, "Nothing to set here: its colours come from its block.")])));
  },

  /** Draw the real prompt (starship) for the settings being edited. */
  previewSoon(ms = 400) {
    clearTimeout(this.prTimer);
    this.prTimer = setTimeout(async () => {
      const box = $("#pr-preview");
      if (!box) return;
      const fresh = this.prLatest();
      try {
        const spans = await invoke("prompt_preview", { settings: this.model.prompt });
        if (!fresh()) return;
        const c = activeColours();
        const col = (v) => (!v ? "" : v.startsWith("#") ? v : c[v] || c[{ white: "foreground", black: "dark_background" }[v.replace("bright_", "")]] || v);
        box.style.background = c.background;
        box.replaceChildren(...spans.map((s) => el("span", { style: { color: col(s.fg) || c.foreground, background: col(s.bg) || "transparent", fontWeight: s.bold ? "700" : "400" } }, s.text)));
      } catch (e) {
        if (fresh()) box.replaceChildren(el("span", { class: "sub" }, String(e)));
      }
    }, ms);
  },
});
