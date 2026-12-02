// Settings from the keyboard: numbers for the first ten pages,
// letters for the desktop pages and help, arrows through the page list and the settings, ⌘[ ⌘] for
// the previous/next page, ⌘F to find a setting (or the page's own search), / for the page's search,
// ? for every shortcut, ⌘W to close. The strip at the bottom names them (like Dispatch's). Plain
// keys never fire while you type in a box, move a slider or a menu, or record a shortcut.
// Which key opens which page: SettingsLogic (tested). Loaded last: the keyboard layer.
"use strict";

/** Every shortcut, once: the ? sheet and Where things are → Keyboard are both drawn from it. */
const KEY_LIST = [
  ["1 … 9, 0", "Apps, My themes, Get themes, Wallpapers, Colours, Get the tools, Setup, Move to another Mac, General, Schedule"],
  ["W  B  J  P  D", "Windows, Bar, Borders, Prompt, Dock & menu bar", "mac"],
  ["H", "Where things are"],
  ["⌘[  ⌘]", "Previous / next page"],
  ["⌘F", "Find a setting on any page (on My themes and Get themes: their own search)"],
  ["/", "The page's search (My themes, Get themes), or its theme menu (Colours, Wallpapers)"],
  ["↑ ↓", "Through the pages (in the list); setting to setting on a page; through the themes (My themes)"],
  ["← →", "From the page to the page list, and back"],
  ["↩  F", "My themes: use the chosen theme, star it"],
  ["← →  ⌥← →", "Bar: move the chosen item; ⌥ (or a chosen pill): the whole pill", "mac"],
  ["⌫  ⌘Z  ⇧⌘Z", "Bar: remove the chosen item; undo, redo (until Apply)", "mac"],
  ["Tab  Space", "Move between controls, press one (as anywhere on the Mac)"],
  ["Esc", "Leave a box, menu or control, so letters and numbers are shortcuts again"],
  ["?", "All shortcuts (Esc closes the list)"],
  ["⌘W", "Close Settings"],
];

const keys = {
  /** The pages you can reach (Linux mode hides the desktop pages). */
  tabs() {
    return [...document.querySelectorAll(".nav-row")].filter((b) => b.offsetParent !== null);
  },
  current() { return settings.tab.split(":")[0]; },

  go(tab, focusTab = false) {
    const b = this.tabs().find((x) => x.dataset.tab === tab);
    if (!b) return;
    settings.show(tab);
    if (focusTab) b.focus();
  },

  step(by) {
    const next = SettingsLogic.stepTab(this.tabs().map((b) => b.dataset.tab), this.current(), by);
    if (next) this.go(next, document.activeElement?.classList.contains("nav-row"));
  },

  /** Where a keystroke belongs to a control, not to Settings. */
  busy(e) {
    if (recording || e.defaultPrevented) return true;
    const t = e.target;
    return t.isContentEditable || t.tagName === "TEXTAREA" || t.tagName === "SELECT"
      || (t.tagName === "INPUT" && t.type !== "checkbox" && t.type !== "radio");
  },

  /** /: the page's own search box, or its theme menu; the setting finder elsewhere. */
  pageSearch() {
    const id = { mine: "#mine-search", themes: "#gt-search", colours: "#co-theme", wallpapers: "#wp-theme" }[this.current()];
    const box = (id && $(id)) || $("#find");
    if (!box || box.offsetParent === null) return toast("This page has no search");
    box.focus();
    box.select?.();
  },

  /** ⌘F: the page's own search where it has one (never two search fields), else Find a setting. */
  find() {
    const own = document.querySelector(`[data-pane="${this.current()}"]`)?.dataset.ownSearch;
    const box = $(own || "#find");
    if (!box || box.offsetParent === null) return toast("This page has no search");
    box.focus();
    box.select?.();
  },

  // ---- My themes: ↑↓ choose a row, ↩ use it, F star it.
  rows() { return this.current() === "mine" ? [...document.querySelectorAll("#mine > .row")] : []; },
  picked: null,
  pick(by) {
    const rows = this.rows();
    if (!rows.length) return false;
    const at = rows.indexOf(this.picked);
    const next = rows[at < 0 ? (by > 0 ? 0 : rows.length - 1) : Math.max(0, Math.min(rows.length - 1, at + by))];
    rows.forEach((r) => { r.classList.toggle("kb-sel", r === next); r.setAttribute("aria-selected", String(r === next)); });
    this.picked = next;
    next.scrollIntoView({ block: "nearest" });
    return true;
  },
  pressInRow(which) {
    const row = this.rows().includes(this.picked) ? this.picked : null;
    if (!row) return false;
    const btn = which === "star" ? row.querySelector(".mine-star") : row.querySelector(".mine-use");
    if (btn && !btn.disabled) btn.click();
    return true;
  },

  // ---- ↑↓ setting to setting: focus the next row's first control. Text boxes, sliders and menus
  // keep their own arrows (busy); Esc leaves them, and ↑↓ go on from that row.
  lastRow: null,
  control(row) {
    return row.querySelector("input:not([type=hidden]):not([disabled]), select:not([disabled]), button:not([disabled])");
  },
  moveRow(by) {
    const pane = document.querySelector(`[data-pane="${this.current()}"]`);
    if (!pane) return false;
    const rows = [...pane.querySelectorAll(".row")].filter((r) => r.offsetParent !== null && this.control(r));
    if (!rows.length) return false;
    const from = document.activeElement?.closest?.(".row") || (pane.contains(this.lastRow) ? this.lastRow : null);
    const at = rows.indexOf(from);
    // Nothing chosen yet: start with the first setting on screen, not the top of the page.
    const body = $("#body").getBoundingClientRect();
    const firstSeen = rows.find((r) => r.getBoundingClientRect().bottom > body.top) || rows[0];
    const next = at < 0 ? firstSeen : rows[at + by];
    if (!next) return false; // past the first or last setting: the page scrolls as usual
    this.lastRow = next;
    this.control(next).focus();
    next.scrollIntoView({ block: "nearest" });
    return true;
  },

  // ---- ? : every shortcut, as a dialog (Esc or a click outside closes it; focus comes back).
  line(k, what) { return el("div", { class: "keys-line" }, el("kbd", { class: "kbd" }, k), el("span", {}, what)); },
  forThisMac() {
    const linux = document.body.classList.contains("linux");
    return KEY_LIST.filter(([, , only]) => !(only === "mac" && linux));
  },
  sheet() {
    const open = $("#keys-sheet");
    if (open) return this.closeSheet();
    this.opener = document.activeElement;
    const close = el("button", { class: "btn sm", onclick: () => this.closeSheet() }, "Close");
    const sheet = el("div", { id: "keys-sheet", class: "backdrop center" },
      el("div", { class: "dialog keys-card", role: "dialog", "aria-modal": "true", "aria-labelledby": "keys-title" },
        el("h2", { id: "keys-title" }, "Keyboard"),
        ...this.forThisMac().map(([k, what]) => this.line(k, what)),
        el("p", { class: "note" }, "Letters and numbers do nothing while you type in a box."),
        el("div", { class: "dialog-actions" }, close)));
    sheet.onclick = (e) => { if (e.target === sheet) this.closeSheet(); };
    // Tab stays inside the dialog (one button).
    sheet.addEventListener("keydown", (e) => { if (e.key === "Tab") { e.preventDefault(); close.focus(); } });
    document.body.append(sheet);
    close.focus();
  },
  closeSheet() {
    $("#keys-sheet")?.remove();
    if (this.opener?.isConnected) this.opener.focus();
  },

  onKey(e) {
    // The Bar page's own keys first (desktop-bar.js): ← → move the chosen item or pill, ⌫ removes
    // it, ⌘Z / ⇧⌘Z undo and redo, Esc lets go of it.
    if (typeof desktop !== "undefined" && desktop.barKey?.(e)) return;
    const cmd = e.metaKey && !e.ctrlKey && !e.altKey;
    // ⌘ shortcuts work even inside a box.
    if (cmd && (e.key === "[" || e.key === "]")) { e.preventDefault(); return this.step(e.key === "]" ? 1 : -1); }
    if (cmd && e.key.toLowerCase() === "f") { e.preventDefault(); return this.find(); }
    if (cmd && e.key.toLowerCase() === "w") { e.preventDefault(); return invoke("hide"); }
    if (e.key === "Escape" && !recording) {
      if ($("#keys-sheet")) { e.preventDefault(); return this.closeSheet(); }
      // Out of a box or control: the letters and numbers are shortcuts again. A menu that's
      // open closes on its own first; the next Esc leaves it.
      const at = document.activeElement;
      if (at && at !== document.body) { this.lastRow = at.closest?.(".row") || this.lastRow; at.blur(); e.preventDefault(); }
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey || this.busy(e)) return;
    if ($("#keys-sheet")) return; // the dialog is open: only Esc and its button

    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    const onTab = document.activeElement?.classList.contains("nav-row");
    const page = SettingsLogic.tabForKey(k);
    if (page) { e.preventDefault(); return this.go(page); }
    if (k === "?") { e.preventDefault(); return this.sheet(); }
    if (k === "/") { e.preventDefault(); return this.pageSearch(); }
    if (k === "f" && this.pressInRow("star")) return e.preventDefault();
    if (k === "Enter" && !onTab && this.pressInRow("use")) return e.preventDefault();
    if (k === "ArrowUp" || k === "ArrowDown") {
      const by = k === "ArrowDown" ? 1 : -1;
      if (onTab) { e.preventDefault(); return this.step(by); }
      // A list to walk (My themes); elsewhere setting to setting (the page scrolls with it).
      if (this.pick(by) || this.moveRow(by)) e.preventDefault();
      return;
    }
    if (k === "ArrowLeft" && !onTab) {
      e.preventDefault();
      return this.tabs().find((b) => b.dataset.tab === this.current())?.focus();
    }
    if (k === "ArrowRight" && onTab) {
      e.preventDefault();
      if (this.pick(1)) return document.activeElement.blur();
      const pane = document.querySelector(`[data-pane="${this.current()}"]`);
      const first = [...pane?.querySelectorAll("button:not([disabled]), input:not([disabled]), select:not([disabled]), a[href]") || []]
        .find((c) => c.offsetParent !== null && !c.closest("#find-box"));
      first?.focus();
    }
  },

  init() {
    // The key next to each page name, and in its tooltip (the rail shows icons only).
    document.querySelectorAll(".nav-row").forEach((b) => {
      const k = SettingsLogic.keyForTab(b.dataset.tab);
      const name = b.querySelector(".row-title")?.textContent.trim();
      b.title = k ? `${name} (${k})` : name;
      if (k) b.append(el("kbd", { class: "kbd", "aria-hidden": "true" }, k));
    });
    // Where things are → Keyboard, from the same list as the ? sheet.
    $("#keys-guide")?.replaceChildren(...KEY_LIST.map(([k, what, only]) =>
      el("div", { class: only === "mac" ? "mac-only" : "" }, el("span", {}, what), el("kbd", { class: "kbd" }, k))));
    // A new page or list starts with nothing chosen.
    const show = settings.show.bind(settings);
    settings.show = (tab) => { this.picked = null; show(tab); };
    document.addEventListener("keydown", (e) => this.onKey(e));
  },
};

keys.init();
