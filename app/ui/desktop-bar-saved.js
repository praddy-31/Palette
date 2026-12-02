// The Bar page's app icons and saved bars.
"use strict";

Object.assign(desktop, {
  // ---------------- app icons

  // One row per app open now and per app you chose an icon for; every installed app behind
  // "Show all installed apps". A glyph name from the icon font's map (typed, with suggestions)
  // or up to 4 characters, previewed in that font. An empty box shows, dimmed, the icon the
  // map gives that app (its built-in icon). Saved with Apply, like the rest of the page.
  appIcons(t) {
    const m = this.model.bar;
    // Read only while drawing: the saved bar has no `icons` key when there are none, so adding
    // an empty one here made the page show "Unsaved changes" on every visit.
    const icons = () => m.icons || {};
    const box = el("div", {}, el("div", { class: "empty" }, "Looking for open apps…"));
    const choices = this.iconChoices ||= invoke("bar_icon_choices").catch(() => ({ glyphs: [], open: [], installed: [], map: {} }));
    choices.then(({ glyphs, open, installed = [], map = {} }) => {
      const byName = (a, b) => a.localeCompare(b, undefined, { sensitivity: "base" });
      const list = el("datalist", { id: "dk-glyphs" }, ...glyphs.map((g) => el("option", { value: g })));
      const row = (app) => {
        const builtIn = map[app] || "";
        const preview = el("span", { class: "dk-glyph", title: "As the bar draws it (needs the icon font)" });
        const show = () => {
          const v = icons()[app] || "";
          preview.textContent = v || builtIn;
          preview.classList.toggle("dim", !v);
        };
        show();
        const input = el("input", { class: "search dk-icon", list: "dk-glyphs", placeholder: builtIn || "built-in", value: icons()[app] || "", spellcheck: "false" });
        const sub = el("div", { class: "sub" });
        const label = () => { sub.textContent = icons()[app] ? "Yours" : builtIn && builtIn !== ":default:" ? "Built-in" : "Built-in: the font's catch-all"; };
        label();
        input.addEventListener("change", () => {
          const v = input.value.trim();
          const ok = !v || /^:[A-Za-z0-9_-]+:$/.test(v) || (![...v].some((c) => /[\s$`\\'"]/.test(c)) && [...v].length <= 4);
          if (!ok) { input.value = icons()[app] || ""; return toast("A glyph name like :ollama: or up to 4 characters", true); }
          if (v.startsWith(":") && glyphs.length && !glyphs.includes(v)) toast(`${v} isn't in the icon font's map: the bar shows nothing for it`, true);
          if (v) (m.icons ||= {})[app] = v;
          else if (m.icons) { delete m.icons[app]; if (!Object.keys(m.icons).length) delete m.icons; }
          show(); label();
          this.changed(t);
        });
        return el("div", { class: "row", "data-app": app.toLowerCase() },
          el("div", {}, el("div", { class: "title" }, app), sub), preview, input);
      };
      const shown = [...new Set([...Object.keys(icons()), ...open])].sort(byName);
      const rest = installed.filter((a) => !shown.includes(a)).sort(byName);
      const more = el("div", { hidden: "" });
      let toggle = null;
      if (rest.length) {
        const search = el("input", { class: "search dk-app-search", type: "search", placeholder: `Search ${rest.length} installed apps`, spellcheck: "false" });
        const rows = el("div", {});
        let built = false;
        search.addEventListener("input", () => {
          const q = search.value.trim().toLowerCase();
          for (const r of rows.children) r.hidden = !!q && !r.dataset.app.includes(q);
        });
        toggle = el("button", { class: "link dk-more-apps" }, `Show all installed apps (${rest.length})`);
        toggle.onclick = () => {
          // Built on first open: a hundred rows aren't drawn for nothing.
          if (!built) { rows.replaceChildren(...rest.map(row)); built = true; }
          more.hidden = !more.hidden;
          toggle.textContent = more.hidden ? `Show all installed apps (${rest.length})` : "Hide installed apps";
          if (!more.hidden) search.focus();
        };
        more.append(search, rows);
      }
      box.replaceChildren(list,
        el("p", { class: "note" }, glyphs.length
          ? `Each app gets a built-in icon from the icon font's map (icon_map.sh, shown dimmed). Type your own to replace it (${glyphs.length} glyphs: type to search, e.g. :ollama:). Empty = built-in.`
          : "The icon font's map isn't installed (~/.config/sketchybar/helpers/icon_map.sh), so the bar shows • for apps. You can still type up to 4 characters per app."),
        ...(shown.length ? shown.map(row) : [el("div", { class: "empty" }, "No open apps found (AeroSpace lists them)")]),
        ...(toggle ? [toggle, more] : []));
    });
    return [el("h3", {}, "App icons"), box];
  },

  // ---------------- saved bars

  savedRow() {
    const list = this.savedBars;
    const using = list.find((b) => b.in_use)?.name;
    const pick = el("select", { class: "select", "aria-label": "Saved bar" },
      ...(using ? [] : [el("option", { value: "" }, list.length ? "Not a saved bar" : "Not saved yet")]),
      ...list.map((b) => el("option", { value: b.name, selected: b.in_use }, b.name)));
    pick.onchange = async () => {
      if (this.dirty("bar")) { pick.value = using || ""; return toast("Apply or revert your changes first", true); }
      if (!pick.value) return;
      await attempt(async () => {
        const r = await invoke("bar_use", { name: pick.value });
        this.report(r, `Now using the bar “${pick.value}”`);
      });
      this.render("bar");
    };
    const row = el("div", { class: "row dk-saved", id: "dk-saved" });
    const ask = (label, value, go) => {
      const input = el("input", { class: "search dk-text", type: "text", value, placeholder: "A name, e.g. Work", spellcheck: "false", maxlength: 40 });
      const ok = btnEl(label, async () => { await attempt(async () => { await go(input.value); }); }, "btn primary");
      input.addEventListener("keydown", (e) => { if (e.key === "Enter") ok.click(); if (e.key === "Escape") { e.stopPropagation(); this.paintSaved(); } });
      row.replaceChildren(el("div", {}, el("div", { class: "title" }, label === "Save" ? "Save this bar as" : `Rename “${using}”`)), input, ok, btnEl("Cancel", () => this.paintSaved()));
      setTimeout(() => input.focus());
    };
    const saveAs = btnEl("Save as…", () => ask("Save", "", async (name) => {
      // Unapplied changes go into the new bar only, never into the one in use before (core).
      const edited = this.dirty("bar") ? JSON.stringify(this.model.bar) : null;
      const saved = await invoke("bar_save_as", { name, settings: edited && this.model.bar });
      if (edited) { this.saved.bar = edited; this.changed("bar"); }
      toast(`Saved as “${saved}”. Apply now saves into it`);
      this.savedBars = await invoke("bar_saved");
      this.paintSaved();
    }));
    const rename = using ? btnEl("Rename…", () => ask("Rename", using, async (name) => {
      await invoke("bar_rename_saved", { name: using, new: name });
      this.savedBars = await invoke("bar_saved");
      this.paintSaved();
    })) : null;
    const del = using ? btnEl("Delete", async () => {
      if (!armed(del, "Click again: delete")) return;
      await attempt(async () => {
        await invoke("bar_delete_saved", { name: using });
        toast(`Deleted “${using}”. The bar on screen stays`);
        this.savedBars = await invoke("bar_saved");
        this.paintSaved();
      });
    }, "btn danger") : null;
    row.append(el("div", {}, el("div", { class: "title" }, "Bar"),
      el("div", { class: "sub" }, using
        ? `Apply saves into “${using}”. Switch here, from the menu bar icon (Bars) or by Schedule`
        : "Save as… keeps this bar under a name, so you can switch between bars")),
    pick, saveAs, ...[rename, del].filter(Boolean));
    return row;
  },

  paintSaved() { $("#dk-saved")?.replaceWith(this.savedRow()); },
});
