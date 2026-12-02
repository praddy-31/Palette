// The Bar page's settings for the chosen item and pill.
"use strict";

const ICON_AND_TEXT = ["Icon and text", "A Nerd Font icon, text, or both", (c) => [c.text("icon", "icon", "dk-short"), c.text("label", "text")]];

/** Now playing's title widths, in characters (0: the icon only). */
const MUSIC_SIZES = [[0, "Icon only"], [8, "Small"], [12, "Medium"], [18, "Large"], [24, "Full"]];

/** The rows of each item kind besides the ones every item has: title, help, the controls
 *  (one or a list) built from itemBox's `controls`, and optionally whether the row applies. */
const ITEM_FIELDS = {
  nowplaying: [
    ["Click", "Play / pause works for Music, Spotify, a browser…: whatever shows in Control Centre", (c) => {
      const { item } = c;
      const mode = item.click === "none" ? "none" : item.click ? "custom" : (item.action ?? "toggle");
      const cmd = c.text("click", "open -a Music");
      cmd.hidden = mode !== "custom";
      return [c.pick([["toggle", "Play / pause"], ["open", "Open the player"], ["none", "Nothing"], ["custom", "Open or run…"]], mode, (v) => {
        cmd.hidden = v !== "custom";
        if (v === "toggle" || v === "open") { item.action = v; item.click = ""; }
        else item.click = v === "none" ? "none" : cmd.value || "open -a Music";
        cmd.value = item.click === "none" ? "" : item.click;
        c.changed();
      }), cmd];
    }],
    ["Beat lines", "Move with what the Mac plays. macOS asks once to let Palette hear it (System Audio Recording); never the microphone, nothing is recorded. Off in Performance mode's “Slower bar”", (c) => c.toggle("beats", true)],
    ["Size", "The pill keeps this width whatever plays; a longer title and artist scroll slowly, or are cut short. Beat lines off as well: just the icon", (c) => {
      const now = c.item.width ?? 24;
      const sizes = MUSIC_SIZES.some(([w]) => w === now) ? MUSIC_SIZES : [...MUSIC_SIZES, [now, `Your own (${now} characters)`]];
      return [c.pick(sizes.map(([w, label]) => [String(w), label]), String(now), (v) => c.set("width", Number(v))), c.pick([["scroll", "Scroll"], ["cut", "Cut short with …"]], (c.item.scroll ?? true) ? "scroll" : "cut", (v) => c.set("scroll", v === "scroll"))];
    }],
  ],
  clock: [["Format", "As for date: %a weekday · %d day · %b month · %H:%M time", (c) => c.text("format", "%a %d %H:%M")]],
  weather: [["Place", "Set in Schedule, which sunrise and sunset use too: change it there", (c) => {
    // The place is Schedule's (one place for the weather and sunrise/sunset).
    const where = el("span", { class: "sub" }, "…");
    invoke("schedule_get").then((sc) => {
      where.textContent = sc.place
        ? `${sc.place}, from Schedule`
        : `Not set in Schedule yet: using "${c.item.location || "your internet address"}" until you set one there`;
    }).catch(() => { where.textContent = "Set in Schedule"; });
    return [where, btnEl("Schedule…", () => settings.show("schedule")),
      c.pick([["C", "°C"], ["F", "°F"]], c.item.units, (v) => c.set("units", v))];
  }]],
  workspaces: [
    ["App icons", "Icons of the windows on each workspace", (c) => c.toggle("show_apps", true)],
    ["Hide empty ones", "Except the one you're on", (c) => c.toggle("hide_empty")],
    ["Every display shows all", "Off: each display's bar shows only the workspaces on that display", (c) => c.toggle("all_displays")],
    ["Which ones", "Every workspace AeroSpace has: the ones it keeps (Windows → How many), any with windows, and a new display's", () => btnEl("Windows…", () => settings.show("windows"))],
  ],
  bluetooth: [
    ["Look", "Level: the icon and number with a line under them. Ring: the icon in a ring that fills. Shape: the device's outline fills",
      (c) => c.pick([["level", "Level"], ["ring", "Icon ring"], ["shape", "Device shape"]], c.item.look || "level", (v) => c.set("look", v))],
    ["Percent", "The number beside the ring or shape", (c) => c.toggle("percent", true), (item) => (item.look || "level") !== "level"],
  ],
  disk: [["Show from", "% full", (c) => c.number("disk_at", 1, 100, c.item.disk_at ?? 80, 80)]],
  // macmon's busy share is steady; the driver's figure jumps between 0 and ~50 at rest.
  gpu: [["Reading", "Busy: how much of the time the GPU works (needs macmon; without it, raw). Raw: the GPU driver's own figure, which jumps between 0 and about 50 when idle",
    (c) => c.pick([["busy", "Busy (steady)"], ["raw", "Raw (the driver's figure)"]], c.item.gpu || "busy", (v) => c.set("gpu", v))]],
  link: [ICON_AND_TEXT],
  script: [ICON_AND_TEXT, ["Script", "Runs with bash; it sets the item with sketchybar --set $NAME", (c) => c.text("path", "~/.config/sketchybar/plugins/my.sh")]],
};

Object.assign(desktop, {
  paintItem() {
    const box = $("#dk-item");
    if (!box) return;
    const m = this.model.bar;
    const pill = this.sel && m.pills[this.sel.p];
    if (!pill) return box.replaceChildren(el("p", { class: "note" }, "Click an item to change what it shows, how often it refreshes and what a click opens; click a pill's edge for its colour, or to split, merge or copy it."));
    const item = this.sel.i != null ? pill.items[this.sel.i] : null;
    box.replaceChildren(...[item ? this.itemBox(item) : null, this.pillBox(pill)].filter(Boolean));
  },

  itemBox(item) {
    const k = this.kind(item.kind);
    const set = (key, v) => { item[key] = v; this.changed("bar"); };
    const controls = {
      item, set,
      changed: () => this.changed("bar"),
      text: (key, placeholder, width = "") => {
        const x = el("input", { class: `search dk-text ${width}`, type: "text", value: item[key] ?? "", placeholder, spellcheck: "false" });
        x.addEventListener("change", () => set(key, x.value));
        return x;
      },
      toggle: (key, dflt = false) => { const x = el("input", { type: "checkbox", class: "switch" }); x.checked = !!(item[key] ?? dflt); x.onchange = () => set(key, x.checked); return x; },
      number: (key, min, max, value, empty) => {
        const x = el("input", { class: "search dk-num", type: "number", min, max, value });
        x.onchange = () => set(key, Number(x.value) || empty);
        return x;
      },
      pick: (options, now, onpick) => {
        const x = el("select", { class: "select" }, ...options.map(([v, label]) => el("option", { value: v, selected: v === now }, label)));
        x.onchange = () => onpick(x.value);
        return x;
      },
    };
    const rows = [];
    const row = ([title, help, build]) => rows.push(settingRow(title, help, ...[build(controls)].flat()));
    const need = this.live.needs?.[item.kind];
    if (need) rows.push(el("p", { class: "warn" }, `${k.name}: ${need}.`));
    if (!["palette", "workspaces", "nowplaying"].includes(item.kind)) {
      const mode = item.click === "none" ? "none" : item.click ? "custom" : "default";
      // Bluetooth's usual click is its own list, not a command.
      const list = item.kind === "bluetooth";
      const usual = list ? "The list of devices" : k.click ? "The usual" : "Nothing";
      const help = mode !== "default" ? null : list ? "Opens the list of connected devices; a second click or leaving it closes it" : k.click && `Opens: ${k.click}`;
      row(["Click", help || "An app: open -a Name · a website or settings pane: open URL", (c) => {
        const cmd = c.text("click", "open -a Calendar   or   open https://…");
        cmd.hidden = mode !== "custom";
        return [c.pick([["default", usual], ["none", "Nothing"], ["custom", "Open or run…"]], mode, (v) => {
          cmd.hidden = v !== "custom";
          set("click", v === "none" ? "none" : v === "default" ? "" : cmd.value || k.click || (list ? "open 'x-apple.systempreferences:com.apple.BluetoothSettings'" : ""));
          cmd.value = item.click;
        }), cmd];
      }]);
    }
    if (k.every > 0) row(["Refresh", "Every … seconds", (c) => c.number("every", 1, 86400, item.every || k.every, 0)]);
    (ITEM_FIELDS[item.kind] || []).filter(([, , , shown]) => !shown || shown(item)).forEach(row);
    if (item.kind !== "palette") {
      row(["Hide in Performance mode", "Gone while Performance mode's “Slower bar” is on, back when it's off (palette desktop bar hide)", (c) => c.toggle("hide_in_performance")]);
    }
    const head = el("div", { class: "dk-item-h" }, el("b", {}, k.name), el("span", { class: "sub" }, k.what), el("span", { class: "spacer" }));
    if (item.kind !== "palette") {
      head.append(el("span", { class: "sub" }, "Move"), btnEl("◀", () => this.moveItem(-1)), btnEl("▶", () => this.moveItem(1)),
        btnEl("Remove", () => this.removeItem(), "btn danger"));
    }
    return el("div", { class: "dk-item" }, head, ...rows);
  },

  pillBox(pill) {
    const m = this.model.bar;
    const fixed = pill.items.some((i) => i.kind === "palette");
    const order = m.pills.map((p, i) => [p, i]).filter(([p]) => p.side === pill.side).map(([, i]) => i);
    const n = order.indexOf(this.sel.p) + 1;
    const where = { left: "left", center: "centre", right: "right" }[pill.side];
    const c = activeColours();
    // Its own colour: like the others, none, or a theme colour.
    const swatch = el("i", { class: "dk-swatch" });
    const colour = el("select", { class: "select", "aria-label": "Pill colour" },
      el("option", { value: "", selected: !pill.colour }, "Like the other pills"),
      el("option", { value: "none", selected: pill.colour === "none" }, "No background"),
      ...COLOUR_KEYS.map((k) => el("option", { value: k, selected: pill.colour === k }, LABEL[k] || k)));
    const paint = () => { swatch.style.background = pill.colour && pill.colour !== "none" ? c[pill.colour] : "transparent"; };
    colour.onchange = () => { pill.colour = colour.value; if (!pill.colour) delete pill.colour; paint(); this.changed("bar"); };
    paint();
    const own = el("input", { type: "checkbox", class: "switch", "aria-label": "Its own opacity" });
    own.checked = pill.opacity != null;
    const op = el("input", { type: "range", min: 0, max: 100, step: 1, value: pill.opacity ?? m.pill.opacity, disabled: pill.opacity == null });
    const out = el("span", { class: "dk-val" }, `${pill.opacity ?? m.pill.opacity}%`);
    own.onchange = () => { if (own.checked) pill.opacity = Number(op.value); else delete pill.opacity; this.changed("bar"); };
    op.addEventListener("input", () => { out.textContent = `${op.value}%`; pill.opacity = Number(op.value); this.changed("bar"); });
    const actions = [];
    if (!fixed) {
      if (this.sel.i > 0) actions.push(btnEl("Split before this item", () => this.pillAction("split", this.sel.i)));
      actions.push(btnEl("Merge with the next", () => this.pillAction("merge")));
      actions.push(btnEl("Copy", () => this.pillAction("duplicate")));
    }
    const remove = btnEl(fixed ? "Remove" : "Remove pill", () => {
      if (pill.items.length > 1 && !armed(remove, `Click again: remove ${pill.items.length} items`)) return;
      m.pills.splice(this.sel.p, 1);
      this.sel = null;
      this.changed("bar");
    }, "btn danger");
    return el("div", { class: "dk-item dk-pill-box" },
      el("div", { class: "dk-item-h" }, el("b", {}, fixed ? "Palette's theme pill" : `Pill ${n} on the ${where}`),
        el("span", { class: "sub" }, `${pill.items.length} item${pill.items.length === 1 ? "" : "s"}`), el("span", { class: "spacer" }),
        el("span", { class: "sub" }, "Move"), btnEl("◀", () => this.movePill(-1)), btnEl("▶", () => this.movePill(1)), remove),
      settingRow("Colour", "Its own background, or like the others (Pills tab)", el("span", { class: "dk-colour" }, swatch, colour)),
      settingRow("Its own opacity", "Off: the Pills tab's", own, el("span", { class: "dk-slider" }, op, out)),
      actions.length ? el("div", { class: "actions" }, ...actions) : null);
  },
});
