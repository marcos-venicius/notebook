// The help (FR-44): what each subject has, and the search over them, which
// ignores case, accents and spaces and marks what matched. Adapted from
// csview. The texts are in the translation files, under `help.`.

import { folded } from "./search.js";
import { keysOf } from "./shortcuts.js";

/**
 * Every subject, with its entries in order. An entry's ways of being done:
 * `action`, a shortcut of ../shortcuts.json; `key`, a key that is not one of
 * them; `type`, what to type; `typed`, the same, translated; and `words`, what
 * is no key, such as a gesture, translated. `detail` says there is a text
 * under it.
 */
export const SUBJECTS = [
  {
    id: "writing",
    entries: [
      { id: "heading", detail: true, ways: [{ type: "# " }] },
      { id: "list", detail: false, ways: [{ type: "- " }] },
      { id: "numbered", detail: true, ways: [{ type: "1. " }] },
      { id: "task", detail: true, ways: [{ type: "[ ] " }, { action: "task" }] },
      { id: "quote", detail: false, ways: [{ type: "> " }] },
      { id: "divider", detail: false, ways: [{ type: "---" }] },
      { id: "bold", detail: false, ways: [{ typed: "bold" }, { action: "bold" }] },
      { id: "italic", detail: false, ways: [{ typed: "italic" }, { action: "italic" }] },
      { id: "underline", detail: true, ways: [{ action: "underline" }] },
      { id: "code", detail: false, ways: [{ typed: "code" }, { action: "code" }] },
      { id: "link", detail: false, ways: [{ typed: "link" }, { action: "link" }] },
      { id: "open_link", detail: true, ways: [{ words: "ctrl_click" }] },
      { id: "item", detail: true, ways: [{ key: "Enter" }] },
      { id: "indent", detail: false, ways: [{ key: "Tab" }, { key: "Shift+Tab" }] },
      { id: "undo", detail: true, ways: [{ action: "undo" }, { action: "redo" }] },
      {
        id: "copy",
        detail: false,
        ways: [{ key: "Ctrl+C" }, { key: "Ctrl+X" }, { key: "Ctrl+V" }],
      },
      { id: "all", detail: false, ways: [{ key: "Ctrl+A" }] },
    ],
  },
  {
    id: "blocks",
    entries: [
      { id: "menu", detail: true, ways: [{ type: "/" }] },
      { id: "insert", detail: false, ways: [{ key: "↓" }, { key: "↑" }, { key: "Enter" }] },
      { id: "code", detail: true, ways: [{ type: "```" }, { key: "Enter" }] },
      { id: "code_keys", detail: true, ways: [{ key: "Tab" }, { key: "Shift+Tab" }] },
      { id: "code_leave", detail: true, ways: [{ key: "↓" }] },
      { id: "table", detail: true, ways: [{ type: "/tabela" }, { type: "/table" }] },
      { id: "cell", detail: true, ways: [{ key: "Tab" }, { key: "Shift+Tab" }] },
      { id: "down", detail: true, ways: [{ key: "Enter" }, { key: "Esc" }] },
      { id: "add", detail: true, ways: [{ words: "plus" }] },
      { id: "cell_menu", detail: true, ways: [{ words: "right_click" }, { key: "Shift+F10" }] },
      { id: "header", detail: true, ways: [] },
    ],
  },
  {
    id: "images",
    entries: [
      { id: "paste", detail: true, ways: [{ key: "Ctrl+V" }] },
      { id: "drop", detail: false, ways: [{ words: "drag" }] },
      { id: "menu", detail: false, ways: [{ type: "/imagem" }, { type: "/image" }] },
      { id: "address", detail: true, ways: [{ type: "![ ]( )" }] },
      { id: "view", detail: true, ways: [{ words: "click" }] },
      { id: "bring", detail: true, ways: [{ words: "hover" }] },
      { id: "clean", detail: true, ways: [] },
    ],
  },
  {
    id: "notes",
    entries: [
      { id: "manager", detail: false, ways: [{ action: "manager" }] },
      { id: "focus", detail: true, ways: [{ action: "manager_focus" }] },
      { id: "new", detail: false, ways: [{ action: "new" }] },
      { id: "open", detail: true, ways: [{ action: "open" }] },
      { id: "move_in", detail: true, ways: [{ key: "j" }, { key: "k" }] },
      { id: "enter", detail: false, ways: [{ key: "Enter" }] },
      { id: "search", detail: true, ways: [{ key: "/" }] },
      { id: "rename", detail: false, ways: [{ key: "r" }, { key: "F2" }] },
      { id: "delete", detail: true, ways: [{ key: "D" }, { key: "Delete" }] },
      { id: "move", detail: true, ways: [{ words: "drag" }] },
      { id: "inside", detail: true, ways: [{ key: "a" }, { key: "d" }, { words: "right_click" }] },
      { id: "lock", detail: true, ways: [{ words: "right_click" }] },
      { id: "private", detail: true, ways: [{ action: "reveal" }] },
      { id: "taken", detail: true, ways: [] },
      { id: "outside", detail: true, ways: [] },
    ],
  },
  {
    id: "tabs",
    entries: [
      { id: "new", detail: false, ways: [{ action: "new" }] },
      { id: "close", detail: true, ways: [{ action: "close" }] },
      { id: "several", detail: true, ways: [] },
      { id: "next", detail: false, ways: [{ action: "next" }, { action: "previous" }] },
      { id: "order", detail: false, ways: [{ words: "drag" }] },
      { id: "quit", detail: true, ways: [{ action: "quit" }] },
      { id: "back", detail: true, ways: [] },
      { id: "one", detail: true, ways: [] },
    ],
  },
  {
    id: "saving",
    entries: [
      { id: "save", detail: false, ways: [{ action: "save" }] },
      { id: "first", detail: true, ways: [] },
      { id: "unsaved", detail: true, ways: [{ words: "dot" }] },
      { id: "inside", detail: true, ways: [{ words: "ring" }] },
      { id: "closing", detail: true, ways: [] },
      { id: "disk", detail: true, ways: [] },
    ],
  },
  {
    id: "sync",
    entries: [
      { id: "connect", detail: true, ways: [] },
      { id: "goes", detail: true, ways: [] },
      { id: "when", detail: true, ways: [] },
      { id: "reload", detail: true, ways: [] },
      { id: "both", detail: true, ways: [] },
      { id: "deleted", detail: true, ways: [] },
      { id: "outside", detail: true, ways: [] },
      { id: "private", detail: true, ways: [] },
      { id: "cloud", detail: true, ways: [] },
      { id: "disconnect", detail: true, ways: [] },
    ],
  },
  {
    id: "find",
    entries: [
      { id: "find", detail: true, ways: [{ action: "find" }] },
      { id: "next", detail: false, ways: [{ key: "Enter" }, { key: "Shift+Enter" }] },
      { id: "close", detail: true, ways: [{ key: "Esc" }] },
      { id: "half", detail: true, ways: [{ action: "half_down" }, { action: "half_up" }] },
    ],
  },
  {
    id: "zoom",
    entries: [
      { id: "change", detail: true, ways: [{ action: "zoom_in" }, { action: "zoom_out" }] },
      { id: "wheel", detail: false, ways: [{ words: "ctrl_wheel" }] },
      { id: "reset", detail: false, ways: [{ action: "zoom_reset" }] },
      { id: "columns", detail: true, ways: [] },
      { id: "wide", detail: true, ways: [{ action: "wide" }] },
    ],
  },
  {
    id: "helix",
    entries: [
      { id: "back", detail: true, ways: [{ key: "Esc" }] },
      { id: "write", detail: true, ways: [{ key: "i" }, { key: "a" }] },
      { id: "open", detail: true, ways: [{ key: "o" }] },
      { id: "move", detail: false, ways: [{ key: "h" }, { key: "j" }, { key: "k" }, { key: "l" }] },
      { id: "words", detail: true, ways: [{ key: "w" }, { key: "b" }] },
      { id: "note", detail: false, ways: [{ key: "gg" }, { key: "ge" }] },
      { id: "line", detail: false, ways: [{ key: "gh" }, { key: "gl" }, { key: "gs" }] },
      { id: "tab", detail: false, ways: [{ key: "gn" }, { key: "gp" }] },
      { id: "select", detail: true, ways: [{ key: "v" }] },
      { id: "word", detail: true, ways: [{ key: "miw" }, { key: "maw" }] },
      { id: "lines", detail: true, ways: [{ key: "x" }] },
      { id: "pair", detail: true, ways: [{ key: "mi(" }, { key: 'mi"' }] },
      { id: "erase", detail: true, ways: [{ key: "d" }] },
      { id: "task", detail: false, ways: [{ key: "Enter" }] },
      { id: "copy", detail: true, ways: [{ key: "y" }] },
      { id: "paste", detail: true, ways: [{ key: "p" }] },
      { id: "undo", detail: false, ways: [{ key: "u" }, { key: "U" }] },
      { id: "find", detail: false, ways: [{ key: "/" }] },
    ],
  },
  {
    id: "settings",
    entries: [
      { id: "settings", detail: true, ways: [{ action: "settings" }] },
      { id: "help", detail: false, ways: [{ action: "help" }] },
      { id: "folder", detail: true, ways: [] },
      { id: "export", detail: true, ways: [] },
      { id: "import", detail: true, ways: [] },
      { id: "unsupported", detail: true, ways: [] },
      { id: "where", detail: false, ways: [{ type: "~/.config/notebook/config.toml" }] },
    ],
  },
];

/**
 * The subjects in the language of `t`, each entry with its ways as they show:
 * `kind` is "key", "type" or "words".
 * @param {(key: string) => string} t
 * @param {import("./shortcuts.js").Shortcut[]} shortcuts
 * @param {boolean} hasSync whether this Notebook has the sync (FR-77)
 */
export function subjectsIn(t, shortcuts, hasSync) {
  const shown = {
    action: (id) => keysOf(shortcuts, id).map((text) => ({ kind: "key", text })),
    key: (text) => [{ kind: "key", text }],
    type: (text) => [{ kind: "type", text }],
    typed: (id) => [{ kind: "type", text: t(`help.typed.${id}`) }],
    words: (id) => [{ kind: "words", text: t(`help.words.${id}`) }],
  };
  // Only what the installed Notebook does is told.
  return SUBJECTS.filter(({ id }) => hasSync || id !== "sync").map(({ id: subject, entries }) => ({
    id: subject,
    name: t(`help.${subject}`),
    intro: t(`help.${subject}.${hasSync && subject === "settings" ? "intro_sync" : "intro"}`),
    entries: entries.map(({ id, detail, ways }) => ({
      label: t(`help.${subject}.${id}`),
      detail: detail ? t(`help.${subject}.${id}.detail`) : "",
      ways: ways.flatMap((way) =>
        Object.entries(way).flatMap(([kind, value]) => shown[kind](value)),
      ),
    })),
  }));
}

/** The letters of `text` with no spaces, each with where it came from, and the end of it all. */
function lettersOf(text) {
  const { letters, from } = folded(text);
  const kept = [...letters].flatMap((letter, index) => (letter.trim() === "" ? [] : [index]));
  return {
    letters: kept.map((index) => letters[index]).join(""),
    from: kept.map((index) => from[index]),
    to: kept.map((index) => from[index + 1]),
  };
}

/** Where `wanted` is in `text`, or null. */
function matchIn(text, wanted) {
  const { letters, from, to } = lettersOf(text);
  const at = letters.indexOf(wanted);
  return at < 0 ? null : { from: from[at], to: to[at + wanted.length - 1] };
}

/**
 * What of `subjects`, as {@link subjectsIn} gives them, has `query`, each
 * entry with where it matched; or null when nothing is searched for.
 */
export function searchHelp(subjects, query) {
  const wanted = lettersOf(query).letters;
  if (wanted === "") {
    return null;
  }
  return subjects.map((subject) => ({
    ...subject,
    entries: subject.entries
      .map((entry) => ({
        ...entry,
        labelMatch: matchIn(entry.label, wanted),
        detailMatch: matchIn(entry.detail, wanted),
        ways: entry.ways.map((way) => ({ ...way, found: matchIn(way.text, wanted) !== null })),
      }))
      .filter(
        ({ labelMatch, detailMatch, ways }) =>
          labelMatch || detailMatch || ways.some(({ found }) => found),
      ),
  }));
}
