// The page's entry point: puts the interface text in place, and ties the tabs,
// the notes, the bar and the question about closing to Rust, which decides
// (presentation/session.rs).

import { translator } from "../lib/i18n.js";
import { actionOf } from "../lib/shortcuts.js";
import { Bar } from "./bar.js";
import { CloseQuestion } from "./closing.js";
import { Editor } from "./editor.js";
import { TabStrip } from "./tabs.js";

const $ = (id) => document.getElementById(id);
const t = translator(JSON.parse($("strings").textContent));

for (const element of document.querySelectorAll("[data-i18n]")) {
  element.textContent = t(element.dataset.i18n);
}
for (const element of document.querySelectorAll("[data-i18n-label]")) {
  const label = t(element.dataset.i18nLabel);
  element.setAttribute("aria-label", label);
  if (element.tagName === "BUTTON") {
    const { shortcut } = element.dataset;
    element.title = shortcut ? `${label} (${shortcut})` : label;
  }
}

const send = (message) => window.ipc.postMessage(JSON.stringify(message));

/** The tab on screen, as Rust last sent it. */
let active = null;
/** What failed last in each tab, by its id, until it is closed or works. */
const failures = new Map();

const editor = new Editor($("note"), {
  label: t("note.label"),
  styleNonce: document.querySelector('meta[name="style-nonce"]').content,
  openLink: (address) => send({ type: "open_link", address }),
  onModified: (id, modified) => send({ type: "modified", id, modified }),
});
const strip = new TabStrip($("tabs-list"), t, send);
const closing = new CloseQuestion(t, (choice, ids) => {
  const saved = choice === "save" ? ids : [];
  const texts = saved.map((id) => ({ id, text: editor.textToSave(id) }));
  send({ type: "close_answer", choice, texts });
  editor.focus();
});
const bar = new Bar(t, (action) => {
  if (action === "forget") {
    fail(active.id, undefined);
  } else {
    send({ type: action, id: active.id });
  }
  editor.focus();
});

function fail(id, text) {
  if (text === undefined) {
    failures.delete(id);
  } else {
    failures.set(id, text);
  }
  bar.draw(active, failures.get(active.id));
}

const replies = {
  tabs({ tabs, active: id }) {
    active = tabs.find((tab) => tab.id === id);
    editor.keepOnly(tabs.map((tab) => tab.id));
    editor.show(id);
    strip.draw(tabs, id);
    bar.draw(active, failures.get(id));
    $("status-name").textContent = active.name;
  },
  saved({ id }) {
    editor.saved(id);
    fail(id, undefined);
  },
  not_saved({ id, reason }) {
    editor.notSaved(id);
    fail(id, reason === null ? undefined : t("bar.not_saved", { reason }));
  },
  load({ id, text }) {
    editor.load(id, text);
    fail(id, undefined);
  },
  not_text: ({ id }) => fail(id, t("bar.not_text")),
  on_disk: ({ id, text }) => editor.onDisk(id, text),
  closing: ({ notes }) => closing.ask(notes),
};
window.notebook = (reply) => replies[reply.type](reply);

const actions = {
  new: () => send({ type: "new_tab" }),
  save: () => send({ type: "save", id: active.id, text: editor.textToSave(active.id) }),
  close: () => send({ type: "close_tab", id: active.id }),
  next: () => strip.step(1),
  previous: () => strip.step(-1),
};
$("tabs-new").addEventListener("click", () => {
  actions.new();
  editor.focus();
});
// Captured, so that the editor does not see them first.
document.addEventListener(
  "keydown",
  (event) => {
    const action = actionOf(event);
    if (action) {
      event.preventDefault();
      event.stopPropagation();
      if (
        active &&
        !closing.open &&
        !(event.repeat && action !== "next" && action !== "previous")
      ) {
        actions[action]();
      }
    }
  },
  true,
);

editor.focus();
// The window waits hidden for this, so it never shows a page half drawn.
document.fonts.ready.then(() => send({ type: "ready" }));
