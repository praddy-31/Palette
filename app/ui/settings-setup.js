// Settings → Setup: wire every app, and the doctor's checks.
"use strict";

Object.assign(settings, {
  // ---------------- setup
  async runSetup(remove) {
    const btn = remove ? $("#remove-all") : $("#setup");
    if (remove && !armed(btn, "Click again to remove")) return;
    btn.disabled = true;
    await attempt(async () => {
      const r = await invoke("setup_all", { remove });
      const changed = r.lines.length;
      const manual = r.lines.filter((l) => l.what.startsWith("needs you"));
      let msg = changed ? `${remove ? "Restored" : "Set up"} ${changed} config${changed === 1 ? "" : "s"}` : "Nothing to change";
      if (r.backup) msg += "; originals backed up";
      if (manual.length) msg += `. ${manual.map((l) => `${l.app}: ${l.what}`).join(" · ")}`;
      toast(msg + (r.problems.length ? ` · ${r.problems.join(" · ")}` : ""), manual.length > 0 || r.problems.length > 0);
    });
    btn.disabled = false;
    await this.renderApps();
    this.check();
  },

  // `palette verify`: one line per app that could be read back.
  async verify() {
    const out = $("#verify-out");
    const btn = $("#verify");
    btn.disabled = true;
    out.replaceChildren(el("div", { class: "busy-line" }, el("span", { class: "spinner" }), "Asking the apps…"));
    try {
      const rows = await invoke("verify");
      out.replaceChildren(...rows.map((r) =>
        el("div", { class: `c${r.status === "off" ? " absent" : ""}` },
          checkMark(r.status),
          el("span", {}, appLabel(r.name)),
          el("span", { class: "d" }, r.detail))));
      if (!rows.length) out.replaceChildren(emptyState("No running app to read back", "Verify asks apps that are open now (the bar, Rex, Zed, VSCodium, Herdr, Orca). Open one and try again."));
    } catch (e) {
      out.replaceChildren(errorCallout(e, () => this.verify()));
    }
    btn.disabled = false;
  },

  // The same apps, groups and order as the Apps tab; apps that aren't installed
  // stay in place but muted, so the two lists always match.
  async check() {
    const out = $("#check-out");
    if (!out.childElementCount) out.replaceChildren(el("div", { class: "busy-line" }, el("span", { class: "spinner" }), "Checking…"));
    try {
      const [rows, apps] = await Promise.all([invoke("check"), invoke("apps")]);
      const byName = new Map(rows.map((r) => [r.name, r]));
      // Wallpaper and light/dark aren't apps for the doctor: say whether they are on.
      for (const a of apps) {
        if ((a.name === "wallpaper" || a.name === "appearance") && !byName.has(a.name)) {
          byName.set(a.name, { name: a.name, status: a.on ? "ok" : "off", detail: a.on ? "on" : "off", notes: [] });
        }
      }
      const own = ["theme", "command", "backups"];
      const groups = SettingsLogic.groupApps([...byName.values()], [["Palette", own], ...GROUPS]);
      const line = (r) => [
        el("div", { class: `c${r.status === "off" ? " absent" : ""}` },
          checkMark(r.status),
          el("span", {}, appLabel(r.name)),
          el("span", { class: "d" }, r.detail)),
        ...r.notes.map(([kind, text]) => el("div", { class: "c" }, el("span"), el("span"),
          el("span", { class: `n${kind === "fix" ? " fix" : kind === "info" ? " info" : ""}` }, kind === "fix" ? `! ${text}` : text))),
      ];
      out.replaceChildren(...groups.flatMap(([title, items]) => [el("h3", {}, title), ...items.flatMap(line)]));
    } catch (e) {
      out.replaceChildren(errorCallout(e, () => this.check()));
    }
  },
});
