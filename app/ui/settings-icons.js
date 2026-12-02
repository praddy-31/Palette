// Settings' icons: the kit's Lucide set (vendor/ui-kit/icons.js) plus the few Lucide icons it lacks,
// drawn the same way (24 grid, stroke scaled to ~1.5 px). Markup asks for one with
// <span class="ic" data-icon="star"></span>; every such span is filled, now and when drawn later.
// No Unicode glyphs as icons: a Nerd Font or a monospace font redraws them (ui-design-styles).
"use strict";

/** Lucide (ISC licence, see vendor/ui-kit/icons.js), same version and grid as the kit's set. */
const MORE_ICONS = {
  image: '<rect width="18" height="18" x="3" y="3" rx="2" ry="2" /> <circle cx="9" cy="9" r="2" /> <path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" />',
  wrench: '<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" />',
  "arrow-right-left": '<path d="m16 3 4 4-4 4" /> <path d="M20 7H4" /> <path d="m8 21-4-4 4-4" /> <path d="M4 17h16" />',
  "panel-top": '<rect width="18" height="18" x="3" y="3" rx="2" /> <path d="M3 9h18" />',
  "panel-bottom": '<rect width="18" height="18" x="3" y="3" rx="2" /> <path d="M3 15h18" />',
  "columns-2": '<rect width="18" height="18" x="3" y="3" rx="2" /> <path d="M12 3v18" />',
  square: '<rect width="18" height="18" x="3" y="3" rx="2" />',
  terminal: '<path d="M12 19h8" /> <path d="m4 17 6-6-6-6" />',
  "rotate-ccw": '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" /> <path d="M3 3v5h5" />',
  minus: '<path d="M5 12h14" />',
  pin: '<path d="M12 17v5" /> <path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z" />',
};

/** The SVG for `name` at `size`, or "" before the kit has loaded or for an unknown name. */
function iconSvg(name, size = 16) {
  const kit = window.uidsIcons;
  if (!kit) return "";
  const body = kit.ICONS[name] ?? MORE_ICONS[name];
  if (!body) { console.warn(`palette: no icon ${name}`); return ""; }
  const stroke = +(1.5 * 24 / size).toFixed(2);
  return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

/** An icon span for code that builds markup (filled at once if the kit is in, else when it loads). */
function ic(name, size) {
  const span = el("span", { class: "ic", "data-icon": name });
  if (size) span.dataset.size = String(size);
  fillIcon(span);
  return span;
}

function fillIcon(span) {
  if (span.dataset.filled === span.dataset.icon) return;
  const svg = iconSvg(span.dataset.icon, Number(span.dataset.size) || 16);
  if (!svg) return;
  span.innerHTML = svg; // our own constant markup, never user text
  span.dataset.filled = span.dataset.icon;
}

function fillIcons(root = document) {
  root.querySelectorAll?.("[data-icon]").forEach(fillIcon);
}

kitReady.then(() => {
  fillIcons();
  // Pages draw rows later (and again on every redraw): fill what they add, and an icon that changed name.
  new MutationObserver((changes) => {
    for (const c of changes) {
      if (c.type === "attributes") fillIcon(c.target);
      else for (const n of c.addedNodes) if (n.nodeType === 1) { if (n.dataset?.icon) fillIcon(n); fillIcons(n); }
    }
  }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-icon"] });
});
