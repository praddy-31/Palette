// Settings → Get themes: the community catalogue, install, update, remove.
"use strict";

Object.assign(settings, {
  // ---------------- get themes
  catalog: null,
  installed: null, // [name, url] of the themes installed from a link or the catalogue
  themesLatest: SettingsLogic.latest(),

  /** Ask for the catalogue (once) and what is installed, then draw. */
  async renderThemes() {
    const fresh = this.themesLatest();
    let catalog = this.catalog;
    if (!catalog) {
      if (!$("#gt-grid").childElementCount) $("#gt-grid").replaceChildren(skeletonRows(3));
      try { catalog = await invoke("catalog"); } catch (e) { if (fresh()) $("#gt-grid").replaceChildren(errorCallout(e, () => this.renderThemes())); return; }
    }
    const installed = await invoke("installed_themes").catch((e) => { toast(String(e), true); return []; });
    if (!fresh()) return;
    this.catalog = catalog;
    this.installed = installed;
    this.drawThemes();
  },

  /** Draw the cards the search and filter leave, from what is loaded (no backend call). */
  drawThemes() {
    if (!this.catalog || !this.installed) return;
    const q = $("#gt-search").value.trim().toLowerCase();
    const f = $("#gt-filter").value;
    const shown = this.catalog.filter((t) => findTheme(t, q, `${t.title} ${t.author}`) &&
      (!f || t.mood === f || (f === "light" && t.mode === "light") || (f === "installed" && t.installed) ||
      (f === "rex" && t.author === "Rex")));
    $("#gt-grid").replaceChildren(...shown.map((t) => this.themeCard(t)));
    if (!shown.length) {
      $("#gt-grid").replaceChildren(emptyState("No theme matches",
        `None of the ${this.catalog.length} themes here is ${q ? `called or tagged "${q}"` : "of that kind"}${f ? ` in ${$("#gt-filter").selectedOptions[0].textContent}` : ""}.`,
        "Show all", () => { $("#gt-search").value = ""; $("#gt-filter").value = ""; $("#gt-search").dispatchEvent(new Event("input")); }));
    }
    // Installed from a link (not in the list).
    const known = new Set(this.catalog.map((t) => t.name));
    const installed = this.installed;
    const others = installed.filter(([n]) => !known.has(n));
    // A link to a theme the catalogue knows installs that catalogue theme, so it shows as a card
    // above, not here. Say so.
    const listed = installed.length - others.length;
    const note = installed.length ? el("div", { class: "sub" },
      `${installed.length} installed: ${others.length} below`
      + (listed ? `, ${listed} among the cards above (filter: Installed)` : "")) : null;
    $("#gt-others").replaceChildren(...(others.length ? [el("h2", {}, "Installed from a link")] : []), ...[note].filter(Boolean), ...others.map(([name, url]) => el("div", { class: "row" },
      el("div", {}, el("div", { class: "title" }, name), el("div", { class: "sub" }, url)),
      btnEl("Update", (b) => this.installTheme(name, b, true)),
      btnEl("Remove…", (b) => this.removeTheme(name, b)))));
  },

  themeCard(t) {
    const c = t.colors;
    // Drawn from the theme's colours, so nothing is downloaded to show it.
    const sw = el("div", { class: "sw" }, tinyDesktop(t));
    const card = el("div", { class: "gt", title: `${t.title} by ${t.author}\n${t.url}` }, sw);
    const acts = el("div", { class: "acts" });
    if (t.installed) {
      acts.append(
        btnEl("Use", async () => { await attempt(async () => { report(await invoke("apply", { name: t.name })); toast(`Now ${t.name}`); }); }, "btn primary"),
        btnEl("Update", (b) => this.installTheme(t.name, b, true, card)));
      const x = btnEl("", (b) => this.removeTheme(t.name, b), "icon-btn sm remove");
      x.append(el("span", { class: "ic", "data-icon": "trash-2", "data-size": "14" }));
      x.title = "Remove this theme (click twice)";
      x.setAttribute("aria-label", `Remove ${t.title || t.name}`);
      acts.append(x);
    } else {
      acts.append(btnEl("Install", (b) => this.installTheme(t.name, b, false, card), "btn primary"));
    }
    if (!t.installed) acts.append(el("span", { class: "badge" }, t.mode === "light" ? "light" : t.mood));
    card.append(el("div", { class: "meta" }, el("div", { class: "ttl" }, t.title || t.name), el("div", { class: "by" }, `by ${t.author}`), contrastBadge(t, true), acts));
    return card;
  },

  async installTheme(source, btn, update = false, card = null) {
    const label = btn.textContent;
    btn.textContent = update ? "Updating…" : "Downloading…";
    card?.classList.add("busy");
    let failed = null;
    try {
      const r = await invoke("install_theme", { source, update });
      toast(`${update ? "Updated" : "Installed"} ${r.name}${r.wallpapers ? ` with ${r.wallpapers} wallpaper${r.wallpapers === 1 ? "" : "s"}` : ""}`);
    } catch (e) { failed = e; toast(String(e), true); btn.textContent = label; }
    card?.classList.remove("busy");
    this.catalog = null;
    await load();
    this.renderThemes();
    return failed;
  },

  /** A link that isn't a theme: offer to browse it as a wallpaper collection. */
  offerWallpapers(url, why) {
    const box = $("#gt-offer");
    box.hidden = false;
    box.replaceChildren(
      el("div", {}, el("b", {}, "This looks like a wallpaper collection"), ` — ${why}`),
      el("div", { class: "actions" },
        el("button", {
          class: "btn primary",
          onclick: () => {
            box.hidden = true;
            this.show("wallpapers");
            $("#gl-url").value = url;
            this.linkLook();
          },
        }, "Browse its images"),
        el("button", { class: "btn", onclick: () => (box.hidden = true) }, "Not now")));
  },

  async removeTheme(name, btn) {
    if (!armed(btn, "Click again")) return toast(`Click again to delete ${name} and its wallpapers`);
    await attempt(async () => { const r = await invoke("remove_theme", { name }); toast(r.message, r.warning); });
    this.catalog = null;
    await load();
    this.renderThemes();
  },
});
