// The editor: with table.js and blocks.js, the only modules that draw with the
// library (NFR-08). The rules are in lib/; here they meet the screen, the
// keyboard and the mouse.

import { linkAt, typed } from "../lib/format.js";
import { FORMATS, KEYS } from "../lib/keys.js";
import { renumber, snap, toggleTask } from "../lib/lists.js";
import { lookOf } from "../lib/look.js";
import { noteLanguage } from "../lib/note.js";
import { replacement } from "../lib/replace.js";
import { endDraft, eraseBeside, tableAt, tableRules, tables } from "../lib/table.js";
import {
  Decoration,
  deleteMarkupBackward,
  drawSelection,
  EditorState,
  EditorView,
  history,
  insertNewlineContinueMarkupCommand,
  keymap,
  Prec,
  redo,
  standardKeymap,
  syntaxTree,
  undo,
  ViewPlugin,
  WidgetType,
} from "../vendor/codemirror.js";
import { blockMenu } from "./blocks.js";
import { drawnTables, enterTable, goToRow, hasFocus, syncTables } from "./table.js";

/** A bullet, a checkbox or a divider, in place of its mark. */
class Sign extends WidgetType {
  constructor(kind, on) {
    super();
    this.kind = kind;
    this.on = on;
  }

  eq(other) {
    return other.kind === this.kind && other.on === this.on;
  }

  toDOM(view) {
    const sign = document.createElement("span");
    sign.className = this.kind;
    if (this.kind === "check") {
      sign.role = "checkbox";
      sign.ariaChecked = String(this.on);
      sign.addEventListener("mousedown", (event) => {
        event.preventDefault();
        if (event.button === 0 && !view.state.readOnly) {
          const change = toggleTask(view.state, view.posAtDOM(sign));
          if (change) {
            view.dispatch(change);
          }
        }
      });
    }
    return sign;
  }

  ignoreEvent() {
    return this.kind === "check";
  }
}

function decorate(view) {
  const all = [];
  const atomic = [];
  for (const { kind, from, to, name, on } of lookOf(view.state, view.visibleRanges)) {
    if (kind === "line") {
      all.push(Decoration.line({ class: name }).range(from));
    } else if (kind === "style") {
      all.push(Decoration.mark({ class: name }).range(from, to));
    } else {
      const widget = kind === "hide" ? undefined : new Sign(kind, on);
      const range = Decoration.replace({ widget }).range(from, to);
      all.push(range);
      atomic.push(range);
    }
  }
  return { decorations: Decoration.set(all, true), atomic: Decoration.set(atomic, true) };
}

/** Works the look out again when what it depends on changes, for what is on screen. */
const look = ViewPlugin.fromClass(
  class {
    constructor(view) {
      Object.assign(this, decorate(view));
    }

    update(update) {
      if (
        update.docChanged ||
        update.selectionSet ||
        update.viewportChanged ||
        syntaxTree(update.state) !== syntaxTree(update.startState)
      ) {
        Object.assign(this, decorate(update.view));
      }
    }
  },
  {
    decorations: (plugin) => plugin.decorations,
    provide: (plugin) =>
      EditorView.atomicRanges.of((view) => view.plugin(plugin)?.atomic ?? Decoration.none),
  },
);

const renumbering = EditorState.transactionFilter.of((transaction) => {
  const changes = transaction.docChanged ? renumber(transaction) : [];
  return changes.length > 0 ? [transaction, { changes, sequential: true }] : transaction;
});

const caretBounds = EditorState.transactionFilter.of((transaction) => {
  const { selection, startState } = transaction;
  if (!selection?.main.empty || transaction.docChanged || !transaction.isUserEvent("select")) {
    return transaction;
  }
  const { head } = selection.main;
  const to = snap(startState, head, startState.selection.main.head);
  return to === head ? transaction : [transaction, { selection: { anchor: to } }];
});

const bound = ({ key, change, pass = false }) => ({
  key,
  run(view) {
    const spec = change(view.state);
    if (spec) {
      view.dispatch(spec, { scrollIntoView: true });
    }
    // A key of ours does nothing else, unless it is one that types.
    return Boolean(spec) || !pass;
  },
});

/** What any text is drawn with: a note, to be written or only read, or a table's cell. */
const drawing = (styleNonce) => [
  // Any `\r` in the text stays there (FR-12).
  EditorState.lineSeparator.of("\n"),
  EditorView.lineWrapping,
  EditorView.cspNonce.of(styleNonce),
  look,
];

/** Ctrl+click on a link opens it (FR-08). */
const links = (openLink) =>
  EditorView.domEventHandlers({
    mousedown(event, view) {
      const pos = event.ctrlKey && event.button === 0 ? view.posAtCoords(event) : null;
      const address = pos === null ? null : linkAt(view.state, pos);
      if (address === null) {
        return false;
      }
      event.preventDefault();
      openLink(address);
      return true;
    },
  });

/** Moves the page and the caret half a screen, together (FR-57). */
function halfScreen(forward) {
  return (view) => {
    const distance = (forward ? 1 : -1) * (view.scrollDOM.clientHeight / 2);
    const { main } = view.state.selection;
    const cell = document.activeElement.closest(".open");
    // A caret out of sight has no place on screen: the page counts instead.
    const from = cell ? null : view.coordsAtPos(main.head);
    const { left, top } = from ?? (cell ?? view.contentDOM.parentElement).getBoundingClientRect();
    const y = top + distance + 1;
    const head = tableAt(view.state, main.head)
      ? view.posAtCoords({ x: left, y }, false)
      : view.moveVertically(main, forward, Math.abs(distance)).head;
    const { scrollTop } = view.scrollDOM;
    view.scrollDOM.scrollTop += distance;
    if (!goToRow(view, left, y - (view.scrollDOM.scrollTop - scrollTop))) {
      view.dispatch({ selection: { anchor: head }, userEvent: "select" });
    }
    return true;
  };
}

const keys = [
  { key: "ArrowDown", run: (view) => enterTable(view, true) },
  { key: "ArrowUp", run: (view) => enterTable(view, false) },
  ...[
    { key: "Enter", change: endDraft, pass: true },
    { key: "Backspace", change: (state) => eraseBeside(state, false), pass: true },
    { key: "Delete", change: (state) => eraseBeside(state, true), pass: true },
    ...KEYS,
  ].map(bound),
  { key: "Mod-d", run: halfScreen(true) },
  { key: "Mod-u", run: halfScreen(false) },
  { key: "Mod-z", run: undo, shift: redo },
  { key: "Mod-y", run: redo },
  { key: "Enter", run: insertNewlineContinueMarkupCommand({ nonTightLists: false }) },
  { key: "Backspace", run: deleteMarkupBackward },
];

/**
 * The notes of every tab, one of them on screen. Each keeps its own undo
 * history, caret and scroll (FR-29).
 *
 * A note is `state`, the library's; `scroll`, where it was left; `saved`, the
 * text on disk, or null when there is none; `sent`, the texts sent to be saved
 * with no answer yet, oldest first; and `modified`, as last told.
 */
export class Editor {
  /**
   * @param {HTMLElement} parent where it goes
   * @param {{ label: string, styleNonce: string, openLink: (address: string) => void,
   *   onModified: (id: number, modified: boolean) => void, t: (key: string) => string,
   *   menu: import("./menu.js").Menu, blockNames: Record<string, string[]> }} options
   *   `styleNonce` lets the library's own styles in, under the page's policy;
   *   `onModified` is told when a note gets unsaved changes, or has none left
   */
  constructor(parent, { label, styleNonce, openLink, onModified, t, menu, blockNames }) {
    this.onModified = onModified;
    this.notes = new Map();
    this.shown = null;
    const drawn = drawing(styleNonce);
    this.extensions = [
      noteLanguage,
      drawn,
      tableRules,
      drawnTables({
        t,
        menu,
        openLink,
        extensions: [
          drawn,
          drawSelection(),
          links(openLink),
          Prec.high(keymap.of(FORMATS.map(bound))),
          keymap.of(standardKeymap),
        ],
        keys: { "Mod-d": halfScreen(true), "Mod-u": halfScreen(false) },
      }),
      blockMenu(t, blockNames),
      history(),
      drawSelection(),
      EditorView.contentAttributes.of({ "aria-label": label }),
      renumbering,
      caretBounds,
      Prec.high(keymap.of(keys)),
      keymap.of(standardKeymap),
      EditorView.inputHandler.of((view, from, to, inserted) => {
        const change = typed(view.state, from, to, inserted);
        if (change) {
          view.dispatch(change, { scrollIntoView: true });
        }
        return Boolean(change);
      }),
      links(openLink),
      EditorView.updateListener.of(({ docChanged, state }) => {
        const note = this.notes.get(this.shown);
        if (note) {
          note.state = state;
          if (docChanged) {
            this.compare(this.shown);
          }
        }
      }),
    ];
    this.blank = this.stateOf("");
    this.view = new EditorView({ parent, state: this.blank });
  }

  focus() {
    syncTables(this.view, true);
  }

  /** Puts `state` on screen, with the focus where it was. */
  setState(state) {
    const focus = hasFocus(this.view);
    this.view.setState(state);
    syncTables(this.view, focus);
  }

  /** A note holding `text`, with nothing to undo. */
  stateOf(text) {
    return EditorState.create({ doc: text, extensions: this.extensions });
  }

  /** The note of tab `id` is now `text`, from the disk, as if never seen before. */
  open(id, text) {
    const state = this.stateOf(text);
    this.notes.set(id, { state, scroll: null, saved: state.doc, sent: [], modified: false });
    if (id === this.shown) {
      this.setState(state);
    }
  }

  /** The text of the note of tab `id`. */
  textOf(id) {
    return this.notes.get(id).state.sliceDoc();
  }

  /** Shows the note of tab `id`, a new one when it was never seen. */
  show(id) {
    if (id === this.shown) {
      return;
    }
    const left = this.notes.get(this.shown);
    if (left) {
      left.scroll = this.view.scrollSnapshot();
    }
    if (!this.notes.has(id)) {
      const state = this.blank;
      this.notes.set(id, { state, scroll: null, saved: state.doc, sent: [], modified: false });
    }
    const { state, scroll } = this.notes.get(id);
    this.shown = id;
    this.setState(state);
    if (scroll) {
      this.view.dispatch({ effects: scroll });
    }
  }

  /** Forgets every note but those of the tabs `ids`. */
  keepOnly(ids) {
    for (const id of this.notes.keys()) {
      if (!ids.includes(id)) {
        this.notes.delete(id);
      }
    }
  }

  /** The text of the note of tab `id`, to be saved. */
  textToSave(id) {
    const { state, sent } = this.notes.get(id);
    sent.push(state.doc);
    return state.sliceDoc();
  }

  /** What was sent first is on disk now. */
  saved(id) {
    this.settle(id, (note) => {
      note.saved = note.sent.shift();
    });
  }

  /** What was sent first is not. */
  notSaved(id) {
    this.settle(id, (note) => note.sent.shift());
  }

  /** What is on disk is now `text`, or nothing when it is null. */
  onDisk(id, text) {
    this.settle(id, (note) => {
      note.saved = text === null ? null : note.state.toText(text);
    });
  }

  /** Puts `text`, from the disk, in place of the note, which undo brings back. */
  load(id, text) {
    this.settle(id, (note) => {
      const change = {
        changes: replacement(note.state.sliceDoc(), text),
        // As it is: our own rules would change what the file has.
        filter: false,
      };
      if (id === this.shown) {
        this.view.dispatch(change);
      } else {
        note.state = note.state.update(change).state;
      }
      note.saved = note.state.doc;
    });
  }

  /** Changes a note, then tells whether it has unsaved changes. */
  settle(id, change) {
    const note = this.notes.get(id);
    if (note) {
      change(note);
      // Rust may have it otherwise: it takes a saved note as unmodified, and
      // more may have been typed since.
      note.modified = null;
      this.compare(id);
    }
  }

  compare(id) {
    const note = this.notes.get(id);
    const modified = note.saved === null || !note.saved.eq(note.state.doc);
    if (modified !== note.modified) {
      note.modified = modified;
      this.onModified(id, modified);
    }
  }
}

/** A note only to be read, with none of its marks showing (FR-25). */
export class Preview {
  /**
   * @param {HTMLElement} parent where it goes
   * @param {string} styleNonce as in {@link Editor}
   */
  constructor(parent, styleNonce) {
    this.extensions = [
      noteLanguage,
      drawing(styleNonce),
      tables,
      drawnTables(null),
      EditorState.readOnly.of(true),
      EditorView.editable.of(false),
    ];
    this.view = new EditorView({ parent, extensions: this.extensions });
  }

  show(text) {
    this.view.setState(EditorState.create({ doc: text, extensions: this.extensions }));
    this.view.scrollDOM.scrollTop = 0;
  }
}
