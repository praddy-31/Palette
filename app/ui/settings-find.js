// Settings → "Find a setting": one search box for every page, in the header of the page on screen
// (pages with a search of their own, My themes and Get themes, hide it: never two search fields).
// It lists matching settings from every page (rows' titles and help, Where things are, every app);
// ↑↓ choose, ↩ goes there and points at the setting, Esc clears. Matching: SettingsLogic.findSettings.
"use strict";

const finder = {
  results: [],
  at: 0,

  box: () => $("#find-box"),
  input: () => $("#find"),
  list: () => $("#find-results"),

  /** Put the box in `page`'s header, or hide it there (a page with its own search, the tour). */
  place(page) {
    const pane = document.querySelector(`[data-pane="${page}"]`);
    const head = pane?.querySelector(".settings-head");
    const box = this.box();
    if (!box) return;
    if (!head || pane.dataset.ownSearch) { box.hidden = true; this.close(); return; }
    box.hidden = false;
    if (box.parentElement !== head) head.append(box);
  },

  /** Every setting on every page, read from the page itself (so it never drifts from what's shown). */
  index() {
    const out = [];
    const titleOf = (page) => document.querySelector(`.nav-row[data-tab="${page}"] .row-title`)?.textContent.trim() || page;
    const visible = (n) => !n.closest(".mac-only") || !document.body.classList.contains("linux");
    for (const pane of document.querySelectorAll(".page[data-pane]")) {
      const page = pane.dataset.pane;
      if (page === "welcome" || !document.querySelector(`.nav-row[data-tab="${page}"]`) || !visible(document.querySelector(`.nav-row[data-tab="${page}"]`))) continue;
      const pageTitle = titleOf(page);
      out.push({ page, pageTitle, title: pageTitle, help: pane.querySelector(".settings-desc")?.textContent.trim() || "" });
      for (const row of pane.querySelectorAll(".row")) {
        const t = row.querySelector(".title");
        if (!t || !visible(row)) continue;
        // The title's own words (not a badge or button inside it).
        const title = [...t.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join(" ").replace(/\s+/g, " ").trim();
        if (title) out.push({ page, pageTitle, title, help: row.querySelector(".sub")?.textContent.trim() || "" });
      }
    }
    // Where things are: each line names a setting and links to its page.
    for (const line of document.querySelectorAll(".guide > div")) {
      const go = line.querySelector("[data-go]");
      if (!go || !visible(line)) continue;
      out.push({ page: go.dataset.go, pageTitle: go.textContent.trim(), title: line.querySelector("span")?.textContent.trim() || "", help: line.querySelector("code")?.textContent || "", guide: true });
    }
    // Every app, even before the Apps page has drawn.
    for (const [name, [label, what]] of Object.entries(LABELS)) {
      out.push({ page: "apps", pageTitle: "Apps", title: label, help: what || "", app: name });
    }
    return out;
  },

  search() {
    const q = this.input().value;
    const list = this.list();
    if (!q.trim()) return this.close();
    this.results = SettingsLogic.findSettings(this.index(), q);
    this.at = 0;
    list.hidden = false;
    this.input().setAttribute("aria-expanded", "true");
    if (!this.results.length) {
      list.replaceChildren(el("div", { class: "find-empty" },
        el("div", { class: "title" }, "No setting matches"),
        el("div", { class: "sub" }, "Try fewer or other words, or look through every place at once:"),
        el("button", { class: "btn sm", onmousedown: (e) => e.preventDefault(), onclick: () => { this.clear(); settings.show("guide"); } }, "Where things are")));
      this.input().removeAttribute("aria-activedescendant");
      return;
    }
    list.replaceChildren(...this.results.map((r, i) => el("div", {
      class: "row two-line", role: "option", id: `find-${i}`, "aria-selected": String(i === this.at),
      onmousedown: (e) => e.preventDefault(), // keep focus in the box until the click lands
      onclick: () => this.go(r),
    }, el("span", { class: "row-title" }, r.title, el("span", { class: "row-sub" }, r.help || "")),
      el("span", { class: "row-meta" }, r.pageTitle))));
    this.input().setAttribute("aria-activedescendant", "find-0");
  },

  move(by) {
    if (!this.results.length) return;
    this.at = (this.at + by + this.results.length) % this.results.length;
    this.list().querySelectorAll("[role=option]").forEach((o, i) => o.setAttribute("aria-selected", String(i === this.at)));
    this.input().setAttribute("aria-activedescendant", `find-${this.at}`);
    this.list().querySelector(`#find-${this.at}`)?.scrollIntoView({ block: "nearest" });
  },

  close() {
    const list = this.list();
    if (list) list.hidden = true;
    this.input()?.setAttribute("aria-expanded", "false");
    this.input()?.removeAttribute("aria-activedescendant");
  },

  clear() { this.input().value = ""; this.close(); },

  /** Open the setting's page and point at it: scrolled into view, briefly marked, focused. */
  async go(r) {
    this.clear();
    this.input().blur();
    if (settings.tab.split(":")[0] !== r.page) settings.show(r.page);
    // Pages draw their rows after asking the core; wait for the row (a second at most).
    for (let i = 0; i < 20; i++) {
      const row = this.rowFor(r);
      if (row) return this.point(row);
      await new Promise((ok) => setTimeout(ok, 50));
    }
  },

  rowFor(r) {
    const pane = document.querySelector(`[data-pane="${r.page}"]`);
    if (!pane || r.guide) return null;
    if (r.app) return pane.querySelector(`.app-row[data-app="${CSS.escape(r.app)}"]`);
    if (r.title === r.pageTitle) return pane.querySelector(".settings-head");
    return [...pane.querySelectorAll(".row")].find((row) => row.querySelector(".title")?.textContent.replace(/\s+/g, " ").trim().startsWith(r.title)) || null;
  },

  point(row) {
    row.scrollIntoView({ block: "center" });
    row.classList.remove("is-found");
    void row.offsetWidth;
    row.classList.add("is-found");
    setTimeout(() => row.classList.remove("is-found"), 1600);
    row.querySelector("input:not([type=hidden]):not([disabled]), select:not([disabled]), button:not([disabled])")?.focus({ preventScroll: true });
  },

  init() {
    const input = this.input();
    input.addEventListener("input", () => this.search());
    input.addEventListener("keydown", (e) => {
      e.stopPropagation(); // the box's keys are its own, not Settings' shortcuts
      if (e.key === "ArrowDown") { e.preventDefault(); this.move(1); }
      else if (e.key === "ArrowUp") { e.preventDefault(); this.move(-1); }
      else if (e.key === "Enter") { e.preventDefault(); if (this.results[this.at] && !this.list().hidden) this.go(this.results[this.at]); }
      else if (e.key === "Escape") {
        e.preventDefault();
        if (input.value) this.clear(); else input.blur();
      } else if (e.metaKey && ["w", "[", "]"].includes(e.key.toLowerCase())) keys.onKey(e);
    });
    input.addEventListener("blur", () => setTimeout(() => this.close(), 120));
    input.addEventListener("focus", () => { if (input.value.trim()) this.search(); });
  },
};

finder.init();
