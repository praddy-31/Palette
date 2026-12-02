// Settings → Dock & menu bar; applies at once.
"use strict";

Object.assign(desktop, {
  async macos() {
    const box = $("#dk-macos");
    let m;
    try { m = await invoke("macos_get"); } catch (e) { return box.replaceChildren(el("div", { class: "empty" }, String(e))); }
    const save = async () => {
      try {
        await invoke("macos_set", { settings: m });
      } catch (e) {
        toast(`${e}\nmacOS may ask to let Palette control System Events (as for dark mode): allow it in System Settings → Privacy & Security → Automation.`, true, 9000);
      }
      this.macos();
    };
    const tog = (k) => { const c = el("input", { type: "checkbox", class: "switch" }); c.checked = m[k]; c.onchange = () => { m[k] = c.checked; save(); }; return c; };
    const edge = el("select", { class: "select" }, ...[["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]].map(([v, l]) => { const o = el("option", { value: v }, l); if (v === m.dock_position) o.selected = true; return o; }));
    edge.onchange = () => { m.dock_position = edge.value; save(); };
    const size = el("input", { type: "range", min: 16, max: 128, value: m.dock_size });
    const out = el("span", { class: "dk-val" }, `${m.dock_size} pt`);
    size.oninput = () => (out.textContent = `${size.value} pt`);
    size.onchange = () => { m.dock_size = Number(size.value); save(); };
    box.replaceChildren(
      el("h2", {}, "Menu bar"),
      settingRow("Hide the menu bar", "It slides down when the pointer reaches the top. Your bar can sit there instead. On a MacBook screen (the notch) windows still stay below it", tog("menu_bar_autohide")),
      el("h2", {}, "Dock"),
      settingRow("Hide the Dock", "It appears when the pointer reaches its edge", tog("dock_autohide")),
      settingRow("Position", null, edge),
      settingRow("Size", null, el("span", { class: "dk-slider" }, size, out)),
      settingRow("Magnify under the pointer", null, tog("dock_magnify")),
    );
  },
});
