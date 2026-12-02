// The Bar page's tray: ready pills, then every item.
"use strict";

Object.assign(desktop, {
  trayBlock() {
    const tab = (id, label) => el("button", { class: `btn${this.trayTab === id && !this.trayQuery ? " on" : ""}`, onclick: () => { this.trayTab = id; this.trayQuery = ""; this.draw("bar"); } }, label);
    const q = el("input", { class: "search dk-tray-q", type: "search", placeholder: "Search items", value: this.trayQuery, spellcheck: "false" });
    q.addEventListener("input", () => { this.trayQuery = q.value.trim().toLowerCase(); this.paintTiles(); });
    return el("div", { class: "dk-tray" },
      el("div", { class: "dk-tray-h" },
        el("div", { class: "seg" }, tab("presets", "Ready pills"), tab("desktop", "Desktop"), tab("system", "Mac"), tab("stats", "Stats"), tab("yours", "Yours")),
        el("span", { class: "spacer" }), q),
      el("div", { id: "dk-tiles" }),
      el("p", { class: "sub", id: "dk-tray-hint" }));
  },

  paintTiles() {
    const box = $("#dk-tiles");
    if (!box) return;
    const m = this.model.bar;
    const c = activeColours();
    const to = this.target();
    const hint = $("#dk-tray-hint");
    if (hint) {
      hint.textContent = to != null
        ? `Click to add to the chosen pill (${m.pills[to].side === "center" ? "centre" : m.pills[to].side}), or drag onto the bar. A ready pill always makes a new pill on that side.`
        : "Choose a pill to add to it, or drag a tile onto the bar. Without one, a click makes a new pill on the right.";
    }
    if (this.trayTab === "presets" && !this.trayQuery) return box.replaceChildren(...this.presetCards(c));
    const q = this.trayQuery;
    const kinds = this.kinds.filter((k) => k.id !== "palette"
      && (q ? `${k.name} ${k.what}`.toLowerCase().includes(q) : k.group === this.trayTab));
    if (!kinds.length) return box.replaceChildren(el("p", { class: "note" }, "Nothing matches"));
    box.replaceChildren(el("div", { class: "dk-tiles" }, ...kinds.map((k) => {
      const on = !this.canAdd(k.id);
      const need = this.live.needs?.[k.id];
      const tile = el("button", {
        class: `dk-tile${on ? " used" : ""}`, disabled: on,
        title: on ? `${k.name} is on the bar already` : `Add ${k.name}`,
        onclick: () => {
          const p = this.target();
          if (p != null) this.addItem(k.id, p, m.pills[p].items.length);
          else this.newPillWith(k.id, "right");
        },
      },
      el("span", { class: "dk-tile-n" }, el("b", { style: { background: c[m.icon_colour] } }), k.name),
      el("span", { class: "dk-tile-w" }, k.what),
      on ? el("span", { class: "badge" }, "on the bar") : null,
      k.network ? el("span", { class: "badge" }, "network") : null,
      need ? el("span", { class: "badge warn" }, need) : null);
      this.pointerDrag(tile, () => { this.dragKind = k.id; }, k.name);
      return tile;
    })));
  },

  presetCards(c) {
    const m = this.model.bar;
    const side = () => (this.sel && m.pills[this.sel.p]?.side) || "right";
    const card = (p) => {
      const go = el("button", { class: `dk-preset${p.sort === "layout" ? " layout" : ""}` },
        el("span", { class: "dk-preset-t" }, p.name, el("span", { class: "sub" }, p.sort === "layout" ? "whole bar" : `${p.kinds.length} items`)),
        p.sort === "pill"
          ? el("span", { class: "dk-mini" }, ...p.kinds.map((k) => el("i", { class: this.canAdd(k) ? "" : "used", title: this.kind(k).name }, this.kind(k).name)))
          : el("span", { class: "dk-tile-w" }, p.what));
      go.title = p.what;
      go.onclick = async () => {
        if (p.sort === "layout" && !armed(go, "Click again: replaces every pill")) return;
        await attempt(async () => {
          const [bar, added] = await invoke("bar_add_preset", { settings: m, id: p.id, side: side() });
          this.model.bar.pills = bar.pills;
          this.sel = added.pill != null ? { p: added.pill, i: null } : null;
          if (added.skipped.length) toast(`Left out: ${added.skipped.join(", ")}`);
          this.changed("bar");
        });
      };
      return go;
    };
    const ps = this.presets?.presets || [];
    return [
      el("div", { class: "dk-presets" }, ...ps.filter((p) => p.sort === "pill").map(card)),
      el("div", { class: "dk-presets" }, ...ps.filter((p) => p.sort === "layout").map(card)),
    ];
  },
});
