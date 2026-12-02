// Settings → Borders (JankyBorders).
"use strict";

Object.assign(desktop, {
  borders() {
    const t = "borders";
    return [
      el("div", { class: "dk-bd-preview" },
        el("div", { class: "dk-win", id: "bd-inactive" }, el("span", {}, "Other window")),
        el("div", { class: "dk-win", id: "bd-active" }, el("span", {}, "Focused window"))),
      el("h2", {}, "Shape"),
      settingRow("Width", "Points", this.slider(t, "width", 1, 20, 0.5)),
      settingRow("Corners", "Round matches macOS windows; square suits square-cornered apps", this.select(t, "style", [["round", "Round"], ["square", "Square"]])),
      settingRow("Sharper on Retina", "Draws at full resolution (hidpi)", this.toggle(t, "hidpi")),
      settingRow("Above or below the window", "Below hides the inner half", this.select(t, "order", [["above", "Above"], ["below", "Below"]])),
      settingRow("Blur", "Blurs what's behind the border (0: none)", this.slider(t, "blur_radius", 0, 40, 1)),
      el("h2", {}, "Colours"),
      settingRow("Focused window", "A theme colour, so it changes with the theme", this.colour(t, "active")),
      settingRow("Fade into", "A second colour makes a gradient", this.colour(t, "active_to", "No gradient")),
      settingRow("Other windows", "The border of every window you're not in", this.colour(t, "inactive")),
      settingRow("How visible", "0 hides the other windows' borders", this.slider(t, "inactive_opacity", 0, 100, 5, "%")),
      el("h2", {}, "No border for"),
      this.appList(t, "ignore"),
    ].concat(this.paintSoon());
  },

  paintBorders() {
    const m = this.model.borders;
    const a = $("#bd-active"), b = $("#bd-inactive");
    if (!m || !a) return;
    const c = activeColours();
    const radius = m.style === "round" ? "12px" : "2px";
    const w = `${Math.max(1, m.width * 0.6)}px`;
    const fill = m.active_to ? `linear-gradient(135deg, ${c[m.active]}, ${c[m.active_to]})` : c[m.active];
    Object.assign(a.style, { borderRadius: radius, padding: w, background: fill });
    const op = m.inactive_opacity / 100;
    Object.assign(b.style, { borderRadius: radius, padding: w, background: `color-mix(in srgb, ${c[m.inactive]} ${op * 100}%, transparent)` });
  },

  /** App names (borders) as chips, with an Add from running apps. */
  appList(tool, path) {
    const list = this.get(tool, path);
    const chips = el("div", { class: "dk-chips" }, ...list.map((name, i) => el("span", { class: "dk-chip" }, name,
      el("button", { class: "link", title: "Remove", onclick: () => { list.splice(i, 1); this.put(tool, path, list); this.draw(tool); } }, "×"))));
    const pick = this.appMenu(el("select", { class: "select" }), (apps) =>
      [["", "Add a running app…"], ...apps.filter(([, n]) => !list.includes(n)).map(([, n]) => [n, n])]);
    pick.onchange = () => {
      if (!pick.value) return;
      list.push(pick.value);
      this.put(tool, path, list);
      this.draw(tool);
    };
    return el("div", {}, chips, el("div", { class: "row" }, el("div", {}, el("div", { class: "sub" }, list.length ? "" : "Every app has a border")), pick));
  },
});
