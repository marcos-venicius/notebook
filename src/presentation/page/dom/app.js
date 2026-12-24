// The page's entry point: puts the interface text in place, and ties the tabs,
// the notes, the manager, the bar and the dialogs to Rust, which decides
// (presentation/session.rs).

import { translator } from "../lib/i18n.js";
import { actionOf } from "../lib/shortcuts.js";
import { Ask } from "./ask.js";
import { Bar } from "./bar.js";
import { CloseQuestion } from "./closing.js";
import { Editor, Preview } from "./editor.js";
import { Manager } from "./manager.js";
import { Menu } from "./menu.js";
import { Opener } from "./opener.js";
import { TabStrip } from "./tabs.js";
import { Welcome } from "./welcome.js";

const $ = (id) => document.getElementById(id);
const t = translator(JSON.parse($("strings").textContent));

for (const element of document.querySelectorAll("[data-i18n]")) {
  element.textContent = t(element.dataset.i18n);
}
for (const element of document.querySelectorAll("[data-i18n-placeholder]")) {
  element.placeholder = t(element.dataset.i18nPlaceholder);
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

/** The tabs, as Rust last sent them, and the one on screen. */
let tabs = [];
let active = null;
/** What failed last in each tab, by its id, until it is closed or works. */
const failures = new Map();

const styleNonce = document.querySelector('meta[name="style-nonce"]').content;
const menu = new Menu();
const editor = new Editor($("note"), {
  label: t("note.label"),
  t,
  menu,
  blockNames: JSON.parse($("block-names").textContent),
  styleNonce,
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

const { compare } = new Intl.Collator(document.documentElement.lang, { numeric: true });
const openNote = (path) => {
  send({ type: "open_note", path });
  editor.focus();
};
const ask = new Ask();
const manager = new Manager(t, compare, {
  send,
  open: openNote,
  leave: () => editor.focus(),
  menu,
  ask,
  fail: (text) => fail(active.id, text),
});
const preview = new Preview($("preview"), styleNonce);
const opener = new Opener(t, compare, {
  open: openNote,
  show: (text) => preview.show(text),
  preview(path) {
    // What is in a tab may not be on disk yet.
    const tab = tabs.find((tab) => tab.path === path);
    if (tab) {
      opener.previewed(path, editor.textOf(tab.id));
    } else {
      send({ type: "preview", path });
    }
  },
});
const welcome = new Welcome(t, (folder) => send({ type: "use_folder", folder }));

function fail(id, text) {
  if (text === undefined) {
    failures.delete(id);
  } else {
    failures.set(id, text);
  }
  bar.draw(active, failures.get(active.id));
}

const replies = {
  welcome: ({ folder }) => welcome.show(folder),
  no_folder: ({ reason }) => welcome.refuse(reason),
  tree({ folder, entries }) {
    welcome.hide();
    manager.setEntries(folder, entries);
    opener.setEntries(entries);
  },
  opened({ id, text }) {
    editor.open(id, text);
    fail(id, undefined);
  },
  not_opened({ path, reason }) {
    const name = path.split("/").at(-1);
    const text =
      reason === null ? t("bar.not_opened_text", { name }) : t("bar.not_opened", { name, reason });
    fail(active.id, text);
  },
  preview: ({ path, text }) => opener.previewed(path, text),
  created: ({ path }) => manager.created(path),
  moved: ({ from, to }) => manager.moved(from, to),
  taken: ({ name, folder }) => manager.taken(name, folder),
  bad_name: ({ why }) => manager.badName(why),
  refused: ({ reason }) => manager.refused(reason),
  tabs({ tabs: list, active: id }) {
    const starts = active === null;
    tabs = list;
    active = tabs.find((tab) => tab.id === id);
    editor.keepOnly(tabs.map((tab) => tab.id));
    editor.show(id);
    strip.draw(tabs, id);
    bar.draw(active, failures.get(id));
    $("status-name").textContent = active.name;
    manager.setTabs(tabs, active);
    if (starts) {
      editor.focus();
    }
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
  open: () => opener.show(),
  manager: () => manager.toggle(),
  new() {
    send({ type: "new_tab" });
    editor.focus();
  },
  save: () => send({ type: "save", id: active.id, text: editor.textToSave(active.id) }),
  close: () => send({ type: "close_tab", id: active.id }),
  next: () => strip.step(1),
  previous: () => strip.step(-1),
};
$("tabs-new").addEventListener("click", actions.new);
$("manager-toggle").addEventListener("click", actions.manager);
// The system's menu never opens: its "Reload" would lose every note.
document.addEventListener("contextmenu", (event) => event.preventDefault());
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
        ![closing, ask, opener].some((modal) => modal.open) &&
        !(event.repeat && action !== "next" && action !== "previous")
      ) {
        actions[action]();
      }
    }
  },
  true,
);

// The window waits hidden for this, so it never shows a page half drawn.
document.fonts.ready.then(() => send({ type: "ready" }));
