// The page's entry point: puts the interface text in place, and ties the tabs,
// the notes, the manager, the bar and the dialogs to Rust, which decides
// (presentation/session.rs).

import { isFrozen } from "../lib/bar.js";
import { translator } from "../lib/i18n.js";
import { isForRust } from "../lib/images.js";
import { lockStep, revealStep, Uses } from "../lib/private.js";
import { actionOf, keysOf } from "../lib/shortcuts.js";
import { cloudView } from "../lib/sync.js";
import { outcome } from "../lib/transfer.js";
import { cleaned, looking, unusedQuestion } from "../lib/unused.js";
import { wordsIn } from "../lib/words.js";
import { percentOf, wheelSteps } from "../lib/zoom.js";
import { Ask } from "./ask.js";
import { Bar } from "./bar.js";
import { CloseQuestion } from "./closing.js";
import { Conflicts } from "./conflicts.js";
import { Editor, Preview } from "./editor.js";
import { FindBar } from "./find.js";
import { Gate } from "./gate.js";
import { HelpScreen } from "./help.js";
import { Manager } from "./manager.js";
import { Menu } from "./menu.js";
import { Opener } from "./opener.js";
import { scroller } from "./scroller.js";
import { SettingsScreen } from "./settings.js";
import { TabStrip } from "./tabs.js";
import { Viewer } from "./viewer.js";
import { Welcome } from "./welcome.js";

const $ = (id) => document.getElementById(id);
const shortcuts = JSON.parse($("shortcuts").textContent);
let translate = translator(JSON.parse($("strings").textContent));
const t = (key, values) => translate(key, values);
let collator;
const compare = (a, b) => collator.compare(a, b);

/** Names a button, or another element, and shows a button's shortcut. */
function putLabel(element) {
  const label = t(element.dataset.i18nLabel);
  element.setAttribute("aria-label", label);
  if (element.tagName === "BUTTON") {
    const { shortcut } = element.dataset;
    element.title = shortcut ? `${label} (${keysOf(shortcuts, shortcut).at(-1)})` : label;
  }
}

/** Puts the interface text in place, in the page's language. */
function putTexts() {
  collator = new Intl.Collator(document.documentElement.lang, { numeric: true });
  for (const element of document.querySelectorAll("[data-i18n]")) {
    element.textContent = t(element.dataset.i18n);
  }
  for (const element of document.querySelectorAll("[data-i18n-placeholder]")) {
    element.placeholder = t(element.dataset.i18nPlaceholder);
  }
  for (const element of document.querySelectorAll("[data-i18n-label]")) {
    putLabel(element);
  }
}
putTexts();

const send = (message) => window.ipc.postMessage(JSON.stringify(message));

/** The tabs, as Rust last sent them, and the one on screen. */
let tabs = [];
let active = null;
/** How the manager was, until it is so again. */
let kept = null;
/** What failed last in each tab, by its id, until it is closed or works. */
const failures = new Map();

const styleNonce = document.querySelector('meta[name="style-nonce"]').content;
const menu = new Menu();
const editor = new Editor($("note"), {
  t,
  menu,
  shortcuts,
  blockNames: JSON.parse($("block-names").textContent),
  styleNonce,
  pickImage: () => send({ type: "pick_images", id: active.id }),
  openLink: (address) => send({ type: "open_link", address }),
  onModified: (id, modified) => send({ type: "modified", id, modified }),
  // Those of the shortcuts, which are further down.
  actions: {
    next: () => actions.next(),
    previous: () => actions.previous(),
    find: () => actions.find(),
  },
  onMode: () => drawMode(),
  onChange: () => {
    find.draw();
    laterStatus();
    laterRemember();
  },
});
const find = new FindBar(editor);
/** The focus, to the note on screen or to what stands before it (FR-70). */
function focusNote() {
  if (gate.open) {
    gate.focus();
  } else {
    editor.focus();
  }
}
const gate = new Gate(
  (id) => {
    if (failures.get(id) === t("private.show_first")) {
      fail(id, undefined);
    }
    send({ type: "reveal", id });
  },
  () => editor.focus(),
);

/** Makes the note of a tab or of the manager private, or no longer so. */
function lock(note) {
  const step = lockStep(note, tabs);
  if (step === "toggle") {
    send({ type: "lock", path: note.path, locked: !note.locked });
  } else {
    fail(active.id, t(`private.${step}`));
  }
}

/** Hides the private notes that nobody has used for a while. */
const uses = new Uses();
function hideUnused() {
  for (const id of uses.due(Date.now())) {
    send({ type: "hide", id });
  }
}
setInterval(hideUnused, 1000);
for (const type of ["keydown", "pointerdown", "wheel"]) {
  window.addEventListener(
    type,
    ({ target }) => {
      if (active && $("sheet").contains(target)) {
        uses.touch(active.id, Date.now());
      }
    },
    { capture: true, passive: true },
  );
}
const strip = new TabStrip($("tabs-list"), t, send, menu, lock, keysOf(shortcuts, "close").at(-1));
const closing = new CloseQuestion(t, (choice, ids) => {
  const saved = choice === "save" ? ids : [];
  const texts = saved.map((id) => ({ id, text: editor.textToSave(id) }));
  send({ type: "close_answer", choice, texts });
  focusNote();
});
const bar = new Bar(t, (action) => {
  if (action === "forget") {
    fail(active.id, undefined);
  } else if (action === "take") {
    // What is not saved is, for the sync to keep it as a copy (FR-79).
    const text = active.modified ? editor.textToSave(active.id) : null;
    send({ type: action, id: active.id, text });
  } else {
    send({ type: action, id: active.id });
  }
  focusNote();
});

const openNote = (path) => {
  send({ type: "open_note", path });
  focusNote();
};
const ask = new Ask();
const manager = new Manager(t, compare, {
  send,
  open: openNote,
  leave: () => focusNote(),
  menu,
  ask,
  lock,
  fail: (text) => fail(active.id, text),
});
const preview = new Preview($("preview"), styleNonce, t);
const opener = new Opener(t, compare, {
  open: openNote,
  show: (text, folder) => preview.show(text, folder),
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
const conflicts = new Conflicts(t, (choices) => send({ type: "import_answer", choices }));
const welcome = new Welcome(t, {
  use: (folder) => send({ type: "use_folder", folder }),
  bringIn: (folder) => send({ type: "import", folder }),
});

/** What every tab has, unsaved changes included. */
const textsOfTabs = () => tabs.map(({ id }) => editor.textOf(id));
const settings = new SettingsScreen(t, send, () => send({ type: "look_first", clean: false }));
const help = new HelpScreen(t, shortcuts, () => settings.sync !== null);

/** The dialogs that open over the app, but for the question about closing. */
const viewer = new Viewer();
const modals = [conflicts, ask, opener, settings, help, viewer];

/** Says how an export or an import went. */
const tell = (reply) => ask.ask(outcome(t, reply), () => {});

/** Calls `run` once, `wait` milliseconds after the last time it was asked for. */
function settled(run, wait) {
  let timer = 0;
  return () => {
    clearTimeout(timer);
    timer = setTimeout(run, wait);
  };
}

/** The mode the notes are in, with the keys of Helix (FR-46). */
function drawMode() {
  const { isOn, normal, selecting } = editor.helix;
  const mode = selecting ? "status.select" : "status.normal";
  $("status-mode").hidden = !isOn;
  $("status-mode").textContent = t(normal ? mode : "status.insert");
}

/** The status line (FR-39): where the note is, and its words or its zoom. */
function drawStatus() {
  if (!active) {
    return;
  }
  const { folder, name } = active;
  $("status-name").textContent = [...folder.split("/").filter(Boolean), name].join(" / ");
  if (editor.zoom === 0) {
    const count = active.hidden ? 0 : wordsIn(editor.textOf(active.id));
    const words = count === 1 ? t("status.word") : t("status.words", { count });
    // A locked note tells nothing of what it has (FR-70).
    $("status-count").textContent = active.hidden ? "" : words;
  } else {
    $("status-count").textContent = `${percentOf(editor.zoom)}%`;
  }
}
const laterStatus = settled(drawStatus, 150);

/** Rust is told how everything is on screen as it changes, to bring it back (FR-56). */
let remembered = "";
const laterRemember = settled(() => {
  if (active) {
    const views = { wide: editor.page.wide, manager: manager.view(), tabs: editor.views() };
    const size = [window.innerWidth, window.innerHeight];
    const now = JSON.stringify({ views, size });
    if (now !== remembered) {
      remembered = now;
      send({ type: "remember", ...views });
    }
  }
}, 250);
for (const type of ["scroll", "keyup", "pointerup", "wheel", "resize"]) {
  window.addEventListener(type, laterRemember, true);
}

function setZoom(zoom) {
  editor.setZoom(zoom);
  drawStatus();
  laterRemember();
}

function setWide(wide) {
  editor.page.setWide(wide);
  $("wide-toggle").setAttribute("aria-pressed", wide);
  laterRemember();
}

/** The lock button: open or shut, as the note on screen is private or not (FR-70). */
function drawLock() {
  const button = $("lock-toggle");
  button.classList.toggle("locked", active.locked);
  button.dataset.i18nLabel = active.locked ? "private.unlock" : "private.lock";
  putLabel(button);
}

function fail(id, text) {
  if (text === undefined) {
    failures.delete(id);
  } else {
    failures.set(id, text);
  }
  // As the app opens, notes come before their tabs.
  if (active) {
    bar.draw(active, failures.get(active.id));
  }
}

/** What the cloud in the top bar is drawn from, as last told. */
const clouds = { sync: "off", standing: { state: "same", reason: null } };

/** The cloud in the top bar, with what is `told` anew. */
function drawCloud(told = {}) {
  Object.assign(clouds, told);
  const cloud = cloudView(clouds.sync, clouds.standing);
  const button = $("sync-cloud");
  button.hidden = cloud === null;
  if (cloud) {
    const label = translate(cloud.key, cloud.values);
    button.title = label;
    button.setAttribute("aria-label", label);
    button.classList.toggle("problem", cloud.isProblem);
  }
}

const replies = {
  settings({ language, chosen, theme, helix, strings }) {
    const root = document.documentElement;
    if (theme === "system") {
      delete root.dataset.theme;
    } else {
      root.dataset.theme = theme;
    }
    settings.draw({ language: chosen, theme, helix: helix ? "on" : "off" });
    editor.helix.use(helix);
    if (strings) {
      translate = translator(strings);
      root.lang = language;
      putTexts();
      settings.drawSync();
      drawCloud();
      if (active) {
        // The tabs, which are drawn again, come right after.
        manager.draw();
        find.draw();
        bar.draw(active, failures.get(active.id));
      }
    }
  },
  restored({ wide, manager: view, tabs: views }) {
    setWide(wide);
    manager.restore(view);
    for (const { id, view } of views) {
      editor.restore(id, view);
    }
    kept = view;
  },
  welcome: ({ folder }) => welcome.show(folder),
  sync(sync) {
    settings.drawSync(sync);
    drawCloud({ sync: sync.state });
  },
  standing: (standing) => drawCloud({ standing }),
  no_folder: ({ reason }) => (settings.open ? settings : welcome).refuse(reason),
  tree({ folder, entries }) {
    welcome.hide();
    settings.setFolder(folder);
    manager.setEntries(folder, entries);
    opener.setEntries(entries);
  },
  opened({ id, text }) {
    editor.open(id, text);
    fail(id, undefined);
    // The tabs may have come first, and the words were counted before the text.
    laterStatus();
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
  dropped({ files, x, y }) {
    editor.unmarkDrop();
    const at = canDrop() ? editor.placeAt(x, y) : null;
    if (at !== null) {
      send({ type: "drop_images", id: active.id, files, at });
    }
  },
  brought(reply) {
    editor.bring(reply);
    fail(reply.id, undefined);
  },
  not_brought({ id, reason }) {
    fail(id, reason === null ? t("bar.not_image") : t("bar.not_brought", { reason }));
  },
  looking: () => ask.ask(looking(t), () => send({ type: "cancel_look" })),
  // The texts are those of now, whatever was typed meanwhile.
  looked: ({ clean }) =>
    send({ type: clean ? "clean_unused" : "find_unused", texts: textsOfTabs() }),
  unused({ count, size, recent }) {
    ask.ask(unusedQuestion(t, { count, size, recent }, document.documentElement.lang), (action) => {
      if (action) {
        send({ type: "look_first", clean: true });
      }
    });
  },
  cleaned: (reply) => ask.ask(cleaned(t, reply), () => {}),
  not_cleaned: (reply) => ask.ask(cleaned(t, reply), () => {}),
  bad_name: ({ why }) => manager.badName(why),
  refused: ({ reason }) => manager.refused(reason),
  tabs({ tabs: list, active: id }) {
    const starts = active === null;
    const cameBack = active?.id !== id;
    tabs = list;
    active = tabs.find((tab) => tab.id === id);
    uses.keep(tabs, Date.now());
    if (cameBack) {
      uses.touch(id, Date.now());
    }
    editor.keepOnly(tabs.map((tab) => tab.id));
    // The images of a private note are not asked for while it is hidden.
    editor.show(id, active.hidden ? null : active.folder);
    for (const tab of tabs) {
      editor.freeze(tab.id, isFrozen(tab));
    }
    gate.draw(active);
    if (active.hidden) {
      // Nothing of a private note stays in sight.
      viewer.hide();
    }
    strip.draw(tabs, id);
    drawLock();
    bar.draw(active, failures.get(id));
    drawStatus();
    find.draw();
    manager.setTabs(tabs, active);
    if (starts) {
      // Showing the first note selected it.
      manager.restore(kept);
      focusNote();
    }
    laterRemember();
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
  closing({ notes, exporting }) {
    // Nothing else may stand before the question.
    for (const modal of modals) {
      modal.hide();
    }
    closing.ask(notes, exporting);
  },
  exported: tell,
  not_exported: tell,
  conflicts: ({ files }) => conflicts.ask(files),
  imported(reply) {
    setWide(reply.wide);
    tell(reply);
  },
  not_imported: tell,
};
window.notebook = (reply) => replies[reply.type](reply);

const actions = {
  open: () => opener.show(),
  manager: () => manager.toggle(),
  manager_focus: () => manager.focus(),
  new() {
    send({ type: "new_tab" });
    focusNote();
  },
  reveal() {
    const step = revealStep(active);
    if (step === "hold") {
      gate.hold();
    } else if (step === "hide") {
      send({ type: "hide", id: active.id });
    }
  },
  save: () => send({ type: "save", id: active.id, text: editor.textToSave(active.id) }),
  close: () => send({ type: "close_tab", id: active.id }),
  quit: () => send({ type: "quit" }),
  next: () => strip.step(1),
  previous: () => strip.step(-1),
  find: () => gate.open || find.show(),
  zoom_in: () => setZoom(editor.zoom + 1),
  zoom_out: () => setZoom(editor.zoom - 1),
  zoom_reset: () => setZoom(0),
  wide: () => setWide(!editor.page.wide),
  settings: () => settings.show(),
  help: () => help.show(),
};
/** Those that go on while their key is held. */
const REPEATED = ["next", "previous", "zoom_in", "zoom_out"];
$("tabs-new").addEventListener("click", actions.new);
// Every box that scrolls, but the notes, does it by code (dom/scroller.js).
for (const id of ["tree", "blocks", "opener-found", "conflicts-list"]) {
  scroller($(id));
}
for (const dialog of document.querySelectorAll(".dialog")) {
  scroller(dialog, { keys: dialog });
}
scroller($("help").querySelector("nav"));
scroller($("help-pane"), { keys: $("help") });

$("manager-toggle").addEventListener("click", actions.manager);
$("lock-toggle").addEventListener("click", () => {
  lock(active);
  focusNote();
});
$("wide-toggle").addEventListener("click", () => {
  actions.wide();
  focusNote();
});
$("help-open").addEventListener("click", actions.help);
$("settings-open").addEventListener("click", actions.settings);
$("sync-cloud").addEventListener("click", actions.settings);

/** The wheel left over from the last turn. */
let rest = 0;
$("note").addEventListener(
  "wheel",
  (event) => {
    if (event.ctrlKey || editor.page.count > 1) {
      event.preventDefault();
      event.stopPropagation();
      const turned = wheelSteps(rest, event);
      rest = turned.rest;
      if (turned.steps !== 0) {
        if (event.ctrlKey) {
          setZoom(editor.zoom + turned.steps);
        } else {
          editor.page.turn(turned.steps < 0);
        }
      }
    }
  },
  { capture: true, passive: false },
);
// An image that was copied is for Rust to read, which the page may not (FR-86).
$("note").addEventListener(
  "paste",
  (event) => {
    if (isForRust(event.clipboardData)) {
      event.preventDefault();
      event.stopPropagation();
      send({ type: "paste_images", id: active.id });
    }
  },
  true,
);
/** Whether files may be dropped on the note now. */
const canDrop = () => !gate.open && !modals.some(({ open }) => open);
/** Shows where files being dragged would go. Text being dragged is the library's. */
function drag({ dataTransfer, clientX, clientY }) {
  if (canDrop() && ["Files", "text/uri-list"].some((type) => dataTransfer.types.includes(type))) {
    editor.markDrop(clientX, clientY);
  } else {
    editor.unmarkDrop();
  }
}
/** What on the page the drag is over. */
let under = null;
document.addEventListener("dragover", drag);
// Over something else, there is no "dragover" until the pointer moves again.
document.addEventListener("dragenter", (event) => {
  under = event.target;
  drag(event);
});
document.addEventListener("dragleave", ({ target }) => {
  // What it was over is left after the next thing is entered.
  if (target === under) {
    editor.unmarkDrop();
  }
});
$("note").addEventListener("view", ({ target }) => viewer.view(target));
$("note").addEventListener("bring", ({ detail }) => {
  send({ type: "bring_image", id: active.id, ...detail });
});
// The system's menu never opens: its "Reload" would lose every note.
document.addEventListener("contextmenu", (event) => event.preventDefault());
// Captured, so that the editor does not see them first.
document.addEventListener(
  "keydown",
  (event) => {
    const action = actionOf(shortcuts, event);
    if (action) {
      event.preventDefault();
      event.stopPropagation();
      // As the window's button, it closes whatever is open (FR-74).
      const isFree =
        action === "quit" || (active && ![closing, ...modals].some(({ open }) => open));
      if (isFree && !(event.repeat && !REPEATED.includes(action))) {
        actions[action]();
      }
    }
  },
  true,
);

// Esc in the note closes the search too, unless a cell or a menu had a use for it.
$("note").addEventListener("keydown", (event) => {
  if (event.key === "Escape" && find.open && !event.defaultPrevented) {
    find.hide();
  }
});

// The window waits hidden for this, so it never shows a page half drawn.
document.fonts.ready.then(() => send({ type: "ready" }));
