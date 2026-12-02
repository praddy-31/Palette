// The Bar page's preview: the bar drawn, and dragging and dropping items, pills and tiles.
"use strict";

Object.assign(desktop, {
  previewBlock() {
    const z = (id, label, title) => el("button", { class: `btn${this.zoom === id ? " on" : ""}`, title, onclick: () => { this.zoom = id; this.draw("bar"); } }, label);
    return el("div", { class: "dk-preview" },
      el("div", { class: "dk-preview-h" },
        el("span", { class: "sub" }, "Drag items, whole pills (by ⋮⋮) or tiles from below. Click to choose; ← → move, ⌫ removes"),
        el("span", { class: "spacer" }),
        el("div", { class: "seg dk-zoom" },
          z("fit", "Fit", "The whole bar shrunk to fit, with its real gaps"),
          z("100", "100%", "Real size, the empty desktop between the sides folded"),
          z("150", "150%", "Larger, for fine dragging"))),
      el("div", { class: "dk-bar-wrap" }, el("div", { class: "dk-bar", id: "dk-bar-preview" })));
  },

  /** The whole bar drawn: the preview, the chosen item's settings and the tray's tiles. */
  paintBar() {
    this.paintPreview();
    this.paintItem();
    this.paintTiles();
  },

  paintPreview() {
    const box = $("#dk-bar-preview");
    const m = this.model.bar;
    if (!box || !m) return;
    const c = activeColours();
    const fit = this.zoom === "fit";
    box.classList.toggle("folded", !fit);
    box.style.background = m.background ? c[m.background] : "transparent";
    box.style.borderRadius = `${m.corner_radius}px`;
    box.style.minHeight = `${m.height}px`;
    box.style.gap = `${m.pill.gap}px`;
    box.style.padding = `0 ${m.padding}px`;
    const side = (s) => {
      const d = el("div", { class: `dk-side ${s}`, title: s === "center" ? "Centre: drop here (behind the notch on a MacBook screen)" : "" },
        ...m.pills.map((p, pi) => [p, pi]).filter(([p]) => p.side === s).map(([p, pi]) => this.pill(p, pi, c)));
      d.style.gap = `${m.pill.gap}px`;
      this.dropZone(d, { side: s });
      return d;
    };
    const gap = (label) => fit ? el("span", { class: "spacer" }) : el("span", { class: "dk-fold", "aria-hidden": "true" }, label);
    box.replaceChildren(side("left"), gap("⋯"), side("center"), gap("⋯"), side("right"));
    const wrap = box.parentElement;
    box.style.transform = "";
    box.style.zoom = this.zoom === "150" ? "1.5" : "";
    if (fit) {
      // A screen-wide bar in a narrower pane: shrink it to fit, like a miniature.
      const scale = Math.min(1, (wrap.clientWidth - 20) / box.scrollWidth);
      box.style.transform = `scale(${scale.toFixed(3)})`;
      wrap.style.height = `${Math.ceil(box.offsetHeight * scale) + 20}px`;
    } else {
      wrap.style.height = "";
    }
  },

  pill(p, pi, c) {
    const m = this.model.bar;
    const fixed = p.items.some((i) => i.kind === "palette");
    const chosen = this.sel && this.sel.p === pi;
    const colour = p.colour === "none" ? "transparent"
      : `color-mix(in srgb, ${c[p.colour || m.pill.colour]} ${p.opacity ?? m.pill.opacity}%, transparent)`;
    const h = m.pill.height;
    const pill = el("div", {
      class: `dk-pill${fixed ? " fixed" : ""}${chosen && this.sel.i == null ? " sel" : ""}`,
      title: fixed ? "Palette's theme pill: drag it by ⋮⋮, or click to choose it" : "Drag by ⋮⋮ to move the whole pill; click to choose it",
      style: {
        background: colour, height: `${h}px`, padding: `0 ${Math.max(4, m.pill.edge - 4)}px`,
        borderRadius: `${Math.min(m.pill.corner_radius, h / 2)}px`,
        border: m.pill.border_width ? `${m.pill.border_width}px solid ${c[m.pill.border_colour]}` : "none",
      },
      onclick: (e) => { e.stopPropagation(); this.sel = { p: pi, i: null }; this.paintBar(); },
    });
    // The grip moves the whole pill (pointer drag: WebKit's own drag of a pill never worked here).
    const grip = el("span", { class: "dk-grip", title: "Drag to move the whole pill", "aria-hidden": "true" }, "⋮⋮");
    this.pointerDrag(grip, () => { this.dragPill = pi; }, fixed ? "Palette's pill" : "Pill");
    pill.append(grip);
    this.dropZone(pill, { p: pi });
    for (const [i, item] of p.items.entries()) pill.append(this.chip(item, pi, i, c, fixed));
    if (!p.items.length) pill.append(el("span", { class: "sub dk-empty" }, "empty: drop items here"));
    return pill;
  },

  chip(item, pi, i, c, fixed) {
    const m = this.model.bar;
    const k = this.kind(item.kind);
    const sel = this.sel && this.sel.p === pi && this.sel.i === i;
    // Short, like the real bar: an icon (the dot) and the real value when the bar runs.
    const SAMPLE = { cpu: "12%", gpu: "4%", temp: "41°", gputemp: "39°", pwr: "6W", mem: "58%", disk: "81%", vpn: "VPN", net: "2.1M",
      battery: "87%", battery_time: "5.1h", volume: "40%", bluetooth: "45", brightness: "70%", weather: "31°", habits: "3/5", dispatch: "3 read", front_app: "Ghostty",
      nowplaying: "Song title – Artist" };
    let face = this.live.values?.[item.kind] || SAMPLE[item.kind] || k.name;
    if (item.kind === "workspaces") face = Array.from({ length: this.workspaceCount() }, (_, n) => n + 1).join(" ");
    if (item.kind === "link" || item.kind === "script") face = item.label || item.icon || k.name;
    if (item.kind === "palette") face = themes.find((x) => x.current)?.name || "Palette";
    if (item.kind === "clock" && !this.live.values?.clock) face = new Date().toLocaleString("en-GB", { weekday: "short", day: "2-digit", hour: "2-digit", minute: "2-digit", hour12: false }).replace(",", "");
    const need = this.live.needs?.[item.kind];
    const notes = [k.what, need, item.hide_in_performance ? "Hidden in Performance mode" : ""].filter(Boolean);
    if (item.kind === "nowplaying") {
      // Cut to its width as the bar does (it scrolls there when Long titles says so).
      const w = item.width ?? 24;
      if (w === 0) face = "";
      else if ([...face].length > w) face = `${[...face].slice(0, w - 1).join("")}…`;
    }
    const chip = el("span", {
      class: `dk-it${sel ? " sel" : ""}${need ? " needs" : ""}${item.hide_in_performance ? " perf" : ""}`,
      draggable: fixed ? "false" : "true", title: `${k.name}: ${notes.join(" · ")}`,
      style: { color: c[m.text_colour], fontSize: `${m.label_size}px` },
      onclick: (e) => { e.stopPropagation(); this.sel = { p: pi, i }; this.paintBar(); },
    }, el("b", { style: { background: c[m.icon_colour], width: `${m.icon_size * 0.55}px`, height: `${m.icon_size * 0.55}px` } }), face);
    if (item.kind === "bluetooth") this.bluetoothFace(chip, item, face, c);
    if (item.kind === "nowplaying" && item.beats !== false) {
      // The beat lines, drawn still (the bar moves them with the music).
      const [lo, hi] = [2, Math.max(6, m.pill.height - 12)];
      chip.prepend(el("span", { class: "dk-beats" }, ...[0.5, 0.9, 0.6, 1, 0.4].map((v) =>
        el("i", { style: { height: `${lo + v * (hi - lo)}px`, background: c[m.icon_colour] } }))));
    }
    if (!fixed) {
      chip.addEventListener("dragstart", (e) => { this.drag = { p: pi, i }; e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", "item"); });
      chip.addEventListener("dragend", () => { this.drag = null; });
    }
    this.dropZone(chip, { p: pi, i });
    return chip;
  },

  /** The Bluetooth item's look, drawn still at the value shown: yellow from 20, green from 60. */
  bluetoothFace(chip, item, face, c) {
    const look = item.look || "level";
    const pct = Math.min(100, parseInt(face, 10) || 0);
    const fill = c[pct < 20 ? "red" : pct < 60 ? "yellow" : "green"];
    const track = `color-mix(in srgb, ${c[this.model.bar.text_colour]} 22%, transparent)`;
    if (look === "level") {
      chip.classList.add("dk-bt-level");
      chip.append(el("i", { class: "dk-bt-line", style: { background: `linear-gradient(90deg, ${fill} ${pct}%, ${track} ${pct}%)` } }));
      return;
    }
    // A ring, or a rounded square standing for the device's outline, around the icon's dot.
    const mark = el("i", { class: `dk-bt-${look}`, style: { background: `conic-gradient(${fill} ${pct}%, ${track} 0)` } });
    chip.firstElementChild.replaceWith(mark);
    if (item.percent === false) chip.replaceChildren(mark);
  },

  /** Drag by pointer, for pills (their grip) and the tray's tiles: WebKit won't start an HTML drag
   *  from a button, and a pill's own drag did not work in WebKit on macOS.
   *  A label follows the pointer; on release, the drop zone under it decides (`data-drop`). */
  pointerDrag(handle, start, label) {
    handle.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      const [x0, y0] = [e.clientX, e.clientY];
      let ghost = null, over = null;
      const move = (ev) => {
        if (!ghost) {
          if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return;
          start();
          ghost = el("div", { class: "dk-ghost" }, label);
          document.body.append(ghost);
        }
        ghost.style.left = `${ev.clientX + 12}px`;
        ghost.style.top = `${ev.clientY + 12}px`;
        const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest("[data-drop]") || null;
        if (t !== over) { over?.classList.remove("over"); over = t; over?.classList.add("over"); }
      };
      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        if (!ghost) return;
        ghost.remove();
        over?.classList.remove("over");
        this.dragged = true; // the click that follows isn't a click
        setTimeout(() => { this.dragged = false; });
        if (over) this.dropAt(JSON.parse(over.dataset.drop));
        else this.dragPill = this.dragKind = null;
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
    });
    handle.addEventListener("click", (e) => { if (this.dragged) { e.stopImmediatePropagation(); e.preventDefault(); } }, true);
  },

  /** Somewhere a dragged item, pill or tile can land: a side, a pill, or before an item. */
  dropZone(node, at) {
    node.dataset.drop = JSON.stringify(at);
    node.addEventListener("dragover", (e) => { e.preventDefault(); e.stopPropagation(); node.classList.add("over"); });
    node.addEventListener("dragleave", () => node.classList.remove("over"));
    node.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); node.classList.remove("over"); this.dropAt(at); });
  },

  dropAt(at) {
    const m = this.model.bar;
    const [d, pill, kind] = [this.drag, this.dragPill, this.dragKind];
    this.drag = this.dragPill = this.dragKind = null;
    // A whole pill: before the pill it's dropped on, or at the end of a side.
    if (pill != null) {
      if (at.side) return this.placePill(pill, { to: at.side });
      if (at.p !== pill) this.placePill(pill, { before: at.p });
      return;
    }
    const target = at.p != null ? m.pills[at.p] : null;
    if (target?.items.some((i) => i.kind === "palette")) return toast("Palette's theme pill holds only the theme", true);
    if (kind) {
      if (at.side) return this.newPillWith(kind, at.side);
      return this.addItem(kind, at.p, at.i ?? target.items.length);
    }
    if (!d) return;
    const r = DesktopLogic.dropItem(m.pills, d, at);
    m.pills = r.pills;
    this.sel = r.sel;
    // Dropped beside the pills: a new pill of its own, which the core places on that side.
    if (at.side) return this.placeNew(at.side);
    this.changed("bar");
  },

  /** The pill just pushed at the end of `pills` moved to the end of its side (the core's order). */
  placeNew(side) {
    return this.placePill(this.model.bar.pills.length - 1, { to: side });
  },

  newItem(kind) {
    const item = { kind };
    if (kind === "link") Object.assign(item, { label: "Link", click: "open https://example.com" });
    if (kind === "script") Object.assign(item, { icon: "", label: "--", path: "~/.config/sketchybar/plugins/my.sh" });
    return item;
  },

  canAdd(kind) {
    return DesktopLogic.canAdd(this.kinds, this.model.bar.pills, kind);
  },

  addItem(kind, p, i) {
    if (!this.canAdd(kind)) return toast(`${this.kind(kind).name} is on the bar already`, true);
    this.model.bar.pills[p].items.splice(i, 0, this.newItem(kind));
    this.sel = { p, i };
    this.changed("bar");
  },

  newPillWith(kind, side) {
    if (!this.canAdd(kind)) return toast(`${this.kind(kind).name} is on the bar already`, true);
    const m = this.model.bar;
    m.pills.push({ side, items: [this.newItem(kind)] });
    this.sel = { p: m.pills.length - 1, i: 0 };
    this.placeNew(side);
  },

  /** Where a tile click goes: the chosen pill, else a new pill on the right. */
  target() {
    const p = this.sel && this.model.bar.pills[this.sel.p];
    return p && !p.items.some((i) => i.kind === "palette") ? this.sel.p : null;
  },
});
