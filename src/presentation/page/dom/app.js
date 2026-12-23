// The page's entry point: puts the interface text in place and tells Rust
// when there is something to show.

import { translator } from "../lib/i18n.js";
import { Editor } from "./editor.js";

const t = translator(JSON.parse(document.getElementById("strings").textContent));

for (const element of document.querySelectorAll("[data-i18n]")) {
  element.textContent = t(element.dataset.i18n);
}
for (const element of document.querySelectorAll("[data-i18n-label]")) {
  const label = t(element.dataset.i18nLabel);
  element.setAttribute("aria-label", label);
  if (element.tagName === "BUTTON") {
    element.title = label;
  }
}

const send = (message) => window.ipc.postMessage(JSON.stringify(message));

const editor = new Editor(document.getElementById("note"), "", {
  label: t("note.label"),
  styleNonce: document.querySelector('meta[name="style-nonce"]').content,
  openLink: (address) => send({ type: "open_link", address }),
});
editor.focus();

// The window waits hidden for this, so it never shows a page half drawn.
document.fonts.ready.then(() => send({ type: "ready" }));
