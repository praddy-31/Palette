// Settings → Windows (AeroSpace): gaps, layout, app rules and keyboard shortcuts.
"use strict";

Object.assign(desktop, {
  windows() {
    const t = "windows";
    const m = this.model.windows;
    const gap = (path, label) => el("label", { class: `dk-gap dk-gap-${path.split("_")[1] || path}` }, el("span", path === "outer_top" ? { id: "dk-top-label" } : {}, label), this.num(t, `gaps.${path}`, 0, 400));
    // With a separate gap for other displays, Top is the MacBook screen's only: say so
    // (changing Top while looking at another display would otherwise seem to do nothing).
    const topLabel = () => (m.gaps.outer_top_other != null ? "Top (MacBook screen)" : "Top");
    const topGap = gap("outer_top", topLabel());
    topGap.querySelector("input").addEventListener("change", () => this.paintTopOther?.());
    const ws = el("div", { class: "dk-ws" });
    const boxes = () => ws.replaceChildren(...Array.from({ length: m.workspaces }, (_, i) => el("i", {}, String(i + 1))));
    boxes();
    const count = this.num(t, "workspaces", 1, 9);
    count.addEventListener("change", boxes);
    const rules = el("div", { class: "dk-rules" }, ...m.rules.map((r, i) => this.rule(r, i)));
    const add = btnEl("Add a rule", async () => {
      const apps = await this.runningApps();
      const [id, name] = apps.find(([id]) => !m.rules.some((r) => r.app_id === id)) || ["com.apple.finder", "Finder"];
      m.rules.push({ app_id: id, app_name: name, action: "float", workspace: 1 });
      this.changed(t);
      this.draw(t);
    });
    // What the bar takes up, for the note (Palette never sets the gaps itself).
    if (this.barRoom === undefined) {
      this.barRoom = null;
      invoke("desktop_get", { name: "bar" }).then((b) => { this.barRoom = b.position === "top" ? Math.max(0, b.y_offset) + b.height : null; this.draw(t); }).catch(() => {});
    }
    return [
      el("h2", {}, "Gaps"),
      el("p", { class: "note" }, "Gaps are the empty space AeroSpace leaves around tiled windows. Top, Left, Right and Bottom are the space between the windows and the edges of the screen; the two \"Between\" gaps are the space between windows that sit next to each other."),
      el("p", { class: "note" }, "AeroSpace counts the edge gaps from the area macOS lets windows use, not from the glass: below the menu bar and beside the Dock while they're always shown, from the screen's edges while they hide. A MacBook screen with a notch is the exception: macOS always keeps the menu bar's strip there, even with the menu bar hidden, so on the MacBook Top counts from below that strip, and your bar sits inside it."),
      el("p", { class: "note" }, "macOS doesn't know about your bar (SketchyBar), so wherever windows can reach the top of the screen the top gap has to leave room for it",
        this.barRoom ? ` (your bar reaches ${this.barRoom} pt down)` : "",
        ". Palette doesn't change the gaps by itself when you change the bar, Dock or menu bar, except with Match the MacBook screen below. AeroSpace re-lays out a workspace when you next visit it. While a hidden Dock is showing, macOS gives windows less room, so they shrink until it hides again (macOS, not Palette; AeroSpace takes a moment to grow them back)."),
      el("div", { class: "dk-gaps" },
        topGap, gap("outer_left", "Left"), gap("outer_right", "Right"), gap("outer_bottom", "Bottom"),
        el("div", { class: "dk-gaps-inner" }, el("i"), el("i"), gap("inner_horizontal", "Between, across"), gap("inner_vertical", "Between, down"))),
      this.topOther(),
      el("h2", {}, "Layout"),
      settingRow("A new workspace starts as", "Tiles: side by side. Accordion: stacked, one in front", this.select(t, "layout", [["tiles", "Tiles"], ["accordion", "Accordion"]])),
      settingRow("Direction", "Auto: across on wide screens, down on tall ones", this.select(t, "orientation", [["auto", "Auto"], ["horizontal", "Across"], ["vertical", "Down"]])),
      this.accordion(),
      el("h2", {}, "Workspaces"),
      settingRow("How many", `Kept even when empty. The bar shows these plus any other workspace with windows. Shortcuts: ${m.modifier}-1… to go, ${m.modifier}-shift-1… to move a window. Spare shortcuts you have stay.`,
        ws, count),
      el("h2", {}, "App rules"),
      el("p", { class: "note" }, "What happens to an app's new windows. Rules you wrote with more conditions stay in your file and aren't listed here."),
      rules, el("div", { class: "actions" }, add),
      el("h2", {}, "Start"),
      settingRow("Start AeroSpace at login", null, this.toggle(t, "start_at_login")),
      el("h2", {}, "Keyboard shortcuts"),
      this.shortcuts(),
      this.applyBar(t),
    ];
  },

  /** A different top gap on displays other than the built-in screen. */
  topOther() {
    const g = this.model.windows.gaps;
    const on = el("input", { type: "checkbox", class: "switch" });
    on.checked = g.outer_top_other != null;
    // Matching the MacBook screen: the bar's reach (offset + height, a top bar Palette manages)
    // plus Top, so windows start as far below the bar everywhere. Worked out again whenever the
    // bar or this page is applied (`follow_bar` in the saved settings).
    const follow = () => (this.barRoom ? this.barRoom + (Number(g.outer_top) || 0) : null);
    const n = el("input", { class: "search dk-num", type: "number", min: 0, max: 400 });
    const fol = el("input", { type: "checkbox", class: "switch" });
    fol.checked = g.follow_bar;
    const folSub = el("div", { class: "sub" });
    const followRow = el("div", { class: "row nested" },
      el("div", {}, el("div", { class: "title" }, "Match the MacBook screen"), folSub), fol);
    const paint = () => {
      const f = follow();
      const following = g.follow_bar && f != null;
      if (following) g.outer_top_other = on.checked ? f : g.outer_top_other;
      n.disabled = following;
      n.value = following ? f : (g.outer_top_other ?? g.outer_top);
      n.hidden = !on.checked;
      followRow.hidden = !on.checked;
      folSub.textContent = f != null
        ? `Other displays get your bar (${this.barRoom} pt) plus Top (${g.outer_top}): ${f} pt from the top of the screen, so windows start ${g.outer_top} pt below the bar there too, the same as on the MacBook. `
          + "Palette works it out again whenever you change the bar or Top. Turn this off to type your own number."
        : "Needs a bar at the top that Palette manages (Bar page) to know how tall it is. Until then, type the number yourself: your bar's height (plus its offset from the top) plus the space you want under it.";
      const l = $("#dk-top-label");
      if (l) l.textContent = on.checked ? "Top (MacBook screen)" : "Top";
    };
    this.paintTopOther = paint;
    on.onchange = () => { g.outer_top_other = on.checked ? Number(n.value) : null; paint(); this.changed("windows"); };
    fol.onchange = () => { g.follow_bar = fol.checked; paint(); this.changed("windows"); };
    n.onchange = () => { const v = Number(n.value); if (v >= 0 && v <= 400) { g.outer_top_other = v; this.changed("windows"); } };
    paint();
    const main = settingRow("Different top gap on other displays",
      "Top above is measured on the MacBook screen from below the notch strip, where your bar already sits. "
      + "An external display or an iPad (Sidecar) with the menu bar hidden has no such strip: windows can reach the very top of the screen and end up behind your bar. "
      + "Turn this on to give those displays their own top gap, counted from the top edge of the screen, so it has to be at least as tall as your bar. Off: every display uses Top.",
      n, on);
    return el("div", {}, main, followRow);
  },

  /** Accordion padding, explained: it only shows on a workspace in accordion layout. */
  accordion() {
    const m = this.model.windows;
    const key = (cmd) => (m.shortcuts || []).find((s) => s.mode === "main" && s.run[0]?.startsWith(cmd))?.key;
    const acc = key("layout accordion"), tiles = key("layout tiles");
    const how = acc ? `Press ${acc} on a workspace to stack it${tiles ? ` (${tiles}: tiles again)` : ""}.` : "Add a shortcut for “layout accordion” below to switch a workspace to it.";
    return settingRow("Accordion padding",
      `In accordion layout the windows lie on top of each other, and the ones behind peek out by this much at the sides. Nothing changes in tiles layout. ${how}`,
      this.num("windows", "accordion_padding", 0, 200));
  },

  /** Every AeroSpace shortcut, by binding mode. */
  shortcuts() {
    const t = "windows";
    const m = this.model.windows;
    const list = m.shortcuts;
    if (!this.commands) invoke("aerospace_commands").then((c) => { this.commands = c; this.draw(t); }).catch(() => {});
    const ids = "dk-cmds";
    const datalist = el("datalist", { id: ids }, ...(this.commands || []).map(([c, what]) => el("option", { value: c }, what)));
    // Workspace shortcuts (modifier-N, modifier-shift-N up to N) follow Workspaces above.
    const auto = (s) => DesktopLogic.shortcutAuto(s, m.modifier, m.workspaces);
    const filter = el("input", { class: "search", type: "search", placeholder: "Find a shortcut or command", value: this.find || "" });
    const counts = DesktopLogic.shortcutCounts(list);
    const modes = [...new Set(["main", ...list.map((s) => s.mode)])];
    const entered = (mode) => list.find((s) => s.run.includes(`mode ${mode}`) && s.mode !== mode)?.key;
    const body = el("div", { class: "dk-keys" });
    const paint = () => {
      const q = (this.find || "").toLowerCase();
      body.replaceChildren(...modes.flatMap((mode) => {
        const rows = list.map((s, i) => [s, i]).filter(([s]) => s.mode === mode && !auto(s)
          && (!q || s.key.toLowerCase().includes(q) || s.run.join(" ").toLowerCase().includes(q)));
        const head = mode === "main" ? "Always on" : `${mode} mode${entered(mode) ? ` · entered with ${entered(mode)}` : ""}`;
        const out = [el("div", { class: "dk-keys-h" }, head,
          el("button", { class: "link", onclick: () => { list.push({ mode, key: "", run: [""] }); this.changed(t); paint(); body.querySelector(`.dk-keys-row[data-i="${list.length - 1}"] .dk-key`)?.focus(); } }, "+ Add"))];
        if (mode === "main" && !q) {
          out.push(el("div", { class: "dk-keys-row locked" },
            el("span", { class: "dk-key" }, `${m.modifier}-1…${m.workspaces}`), el("span", { class: "sub" }, `Go to workspace 1…${m.workspaces}; with shift: move the window there (set by How many, above)`)));
        }
        return out.concat(rows.map(([s, i]) => this.shortcut(s, i, counts[`${s.mode} ${s.key}`] > 1, ids, paint)));
      }));
    };
    filter.addEventListener("input", () => { this.find = filter.value; paint(); });
    paint();
    return el("div", {},
      el("p", { class: "note" }, "Type a shortcut (alt-shift-h) or press Record and then the keys. A shortcut AeroSpace already uses goes to AeroSpace first, so type those. Several commands: separate them with ;"),
      filter, datalist, body);
  },

  shortcut(s, i, dup, ids, repaint) {
    const t = "windows";
    const list = this.model.windows.shortcuts;
    const key = el("input", { class: `search dk-key${dup ? " bad" : ""}`, type: "text", value: s.key, placeholder: "alt-h", spellcheck: "false", title: dup ? "Used twice in this mode" : "" });
    key.addEventListener("change", () => { s.key = key.value.trim(); this.changed(t); repaint(); });
    const rec = el("button", { class: "btn", title: "Record: press the keys" }, "⏺");
    rec.onclick = () => this.record(rec, (combo) => { s.key = combo; this.changed(t); repaint(); });
    const cmd = el("input", { class: "search dk-text", type: "text", value: s.run.join("; "), list: ids, placeholder: "focus left", spellcheck: "false" });
    cmd.addEventListener("change", () => { s.run = cmd.value.split(";").map((c) => c.trim()).filter(Boolean); this.changed(t); });
    const what = (this.commands || []).find(([c]) => c === s.run[0])?.[1];
    if (what) cmd.title = what;
    const remove = el("button", { class: "btn", title: "Remove this shortcut", onclick: () => { list.splice(i, 1); this.changed(t); repaint(); } }, "×");
    return el("div", { class: "dk-keys-row", "data-i": i }, key, rec, cmd, remove);
  },

  /** The next key pressed (with modifiers) as AeroSpace writes it. */
  record(btn, done) {
    const stop = () => { window.removeEventListener("keydown", on, true); btn.classList.remove("on"); btn.textContent = "⏺"; clearTimeout(timer); };
    const on = (e) => {
      if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
      e.preventDefault(); e.stopPropagation();
      const k = DesktopLogic.aerospaceKey(e.code);
      stop();
      if (!k) return toast(`${e.code} isn't a key AeroSpace can use`, true);
      done([e.ctrlKey && "ctrl", e.metaKey && "cmd", e.altKey && "alt", e.shiftKey && "shift", k].filter(Boolean).join("-"));
    };
    btn.classList.add("on");
    btn.textContent = "…";
    window.addEventListener("keydown", on, true);
    const timer = setTimeout(stop, 6000);
  },

  rule(r, i) {
    const t = "windows";
    const m = this.model.windows;
    // Built from the rule each time, so a refill keeps the app picked (saved or not).
    const app = this.appMenu(el("select", { class: "select" }, el("option", { value: r.app_id }, r.app_name || r.app_id)), (apps) =>
      [[r.app_id, r.app_name || r.app_id], ...apps.filter(([id]) => id !== r.app_id)]);
    app.onchange = () => { r.app_id = app.value; r.app_name = app.selectedOptions[0].textContent; this.changed(t); };
    const action = el("select", { class: "select" },
      ...[["float", "Floats"], ["tile", "Tiles"], ["workspace", "Opens on workspace"]].map(([v, l]) => {
        const o = el("option", { value: v }, l);
        if (v === r.action) o.selected = true;
        return o;
      }));
    const where = el("input", { class: "search dk-num", type: "number", min: 1, max: m.workspaces, value: r.workspace });
    where.hidden = r.action !== "workspace";
    action.onchange = () => { r.action = action.value; where.hidden = r.action !== "workspace"; this.changed(t); };
    where.onchange = () => { r.workspace = Math.min(m.workspaces, Math.max(1, Number(where.value) || 1)); this.changed(t); };
    const remove = el("button", { class: "btn", title: "Remove this rule", onclick: () => { m.rules.splice(i, 1); this.changed(t); this.draw(t); } }, "×");
    return el("div", { class: "row dk-rule" }, app, action, where, remove);
  },
});
