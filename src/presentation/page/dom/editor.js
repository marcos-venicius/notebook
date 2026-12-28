// The editor: with columns.js, table.js and blocks.js, the only modules that
// draw with the library (NFR-08). The rules are in lib/; here they meet the screen, the
// keyboard and the mouse.

import { isInBlock, lineUnder, skipsFence } from "../lib/code.js";
import {
  countOf,
  currentMatch,
  finding,
  matchFrom,
  nextMatch,
  search,
  selectedText,
} from "../lib/find.js";
import { linkAt, typed } from "../lib/format.js";
import { frozen, isRefused, setFrozen } from "../lib/frozen.js";
import { caretOf, lineOfCaret, pasted } from "../lib/helix.js";
import {
  dropPlace,
  insertImages,
  markdownOf,
  noteFolder,
  replaceAddress,
  setFolder,
} from "../lib/images.js";
import { FORMATS, KEYS } from "../lib/keys.js";
import { renumber, snap, toggleTask } from "../lib/lists.js";
import { lookOf } from "../lib/look.js";
import { noteLanguage } from "../lib/note.js";
import { replacement } from "../lib/replace.js";
import { editorKeys } from "../lib/shortcuts.js";
import { endDraft, eraseBeside, openCell, tableAt, tableRules, tables } from "../lib/table.js";
import {
  Decoration,
  deleteMarkupBackward,
  drawSelection,
  EditorSelection,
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
import { Columns } from "./columns.js";
import { collapse, extendRows, Helix, runKey } from "./helix.js";
import { Picture } from "./picture.js";
import { scroller } from "./scroller.js";
import { drawnTables, enterTable, goToRow, rowsAt } from "./table.js";

/** A bullet, a checkbox, a divider or the language of a block, in place of its mark. */
class Sign extends WidgetType {
  constructor({ kind, on, name }) {
    super();
    this.kind = kind;
    this.on = on;
    this.name = name;
  }

  eq(other) {
    return other.kind === this.kind && other.on === this.on && other.name === this.name;
  }

  toDOM(view) {
    const sign = document.createElement("span");
    sign.className = this.kind;
    sign.textContent = this.name ?? "";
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

/** What is drawn in place of the part of the note that `look` is of. */
const signOf = (t, state, look) =>
  look.kind === "image" ? new Picture(look, state.field(noteFolder), t) : new Sign(look);

function decorate(t, view) {
  const all = [];
  const atomic = [];
  for (const one of lookOf(view.state, view.visibleRanges)) {
    const { kind, from, to, name } = one;
    if (kind === "line") {
      all.push(Decoration.line({ class: name }).range(from));
    } else if (kind === "style") {
      all.push(Decoration.mark({ class: name }).range(from, to));
    } else if (kind === "image" && from === to) {
      const widget = new Picture({ ...one, near: true }, view.state.field(noteFolder), t);
      all.push(Decoration.widget({ widget, side: 1 }).range(to));
    } else {
      const widget = kind === "hide" ? undefined : signOf(t, view.state, one);
      const range = Decoration.replace({ widget }).range(from, to);
      all.push(range);
      atomic.push(range);
    }
  }
  return { decorations: Decoration.set(all, true), atomic: Decoration.set(atomic, true) };
}

/** Works the look out again when what it depends on changes, for what is on screen. */
const look = (t) =>
  ViewPlugin.fromClass(
    class {
      constructor(view) {
        Object.assign(this, decorate(t, view));
      }

      update(update) {
        if (
          update.docChanged ||
          update.selectionSet ||
          update.viewportChanged ||
          update.state.field(noteFolder, false) !== update.startState.field(noteFolder, false) ||
          syntaxTree(update.state) !== syntaxTree(update.startState)
        ) {
          Object.assign(this, decorate(t, update.view));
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
const drawing = (styleNonce, t) => [
  // Any `\r` in the text stays there (FR-12).
  EditorState.lineSeparator.of("\n"),
  EditorView.lineWrapping,
  EditorView.cspNonce.of(styleNonce),
  look(t),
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

/** What a search finds, the match it is at apart. Those in tables are marked by table.js. */
const matches = EditorView.decorations.compute([finding, "selection"], (state) => {
  const current = currentMatch(state);
  return Decoration.set(
    state
      .field(finding)
      .matches.map(({ from, to }, index) =>
        Decoration.mark({ class: index === current ? "found current" : "found" }).range(from, to),
      ),
  );
});

/** Moves the page and the caret half a screen, together (FR-57); in SELECT, extending the selection. */
function halfScreen(helix, forward) {
  return (view) => {
    const distance = (forward ? 1 : -1) * (view.dom.parentElement.clientHeight / 2);
    const { main } = view.state.selection;
    const cell = document.activeElement.closest(".open");
    if (helix.selecting) {
      // The selection of a cell stays in it.
      if (!cell) {
        const change = extendRows(view, forward, Math.abs(distance));
        view.scrollDOM.scrollTop += distance;
        view.dispatch(change, { scrollIntoView: true });
      }
      return true;
    }
    // A caret out of sight has no place on screen: the page counts instead.
    const from = cell ? null : view.coordsAtPos(main.head);
    const { left, top } = from ?? (cell ?? view.contentDOM.parentElement).getBoundingClientRect();
    const y = top + distance + 1;
    const head = tableAt(view.state, main.head)
      ? view.posAtCoords({ x: left, y }, false)
      : view.moveVertically(main, forward, Math.abs(distance)).head;
    if (view.dom.closest(".many")) {
      // The columns follow the caret by themselves.
      view.dispatch({ selection: { anchor: head }, scrollIntoView: true, userEvent: "select" });
      return true;
    }
    const { scrollTop } = view.scrollDOM;
    view.scrollDOM.scrollTop += distance;
    if (!goToRow(view, left, y - (view.scrollDOM.scrollTop - scrollTop))) {
      view.dispatch({ selection: { anchor: head }, userEvent: "select" });
    }
    return true;
  };
}

/** Up or down over the fence that closes a block of code (FR-62). */
function overFence(view, forward) {
  const { main } = view.state.selection;
  if (!main.empty) {
    return false;
  }
  const next = view.moveVertically(main, forward);
  const change = forward ? lineUnder(view.state, next.head) : null;
  if (!change && !skipsFence(view.state, next.head)) {
    return false;
  }
  const selection = EditorSelection.create([view.moveVertically(next, forward)]);
  view.dispatch(change ?? { selection, userEvent: "select" }, { scrollIntoView: true });
  return true;
}

const keys = [
  { key: "ArrowDown", run: (view) => enterTable(view, true) || overFence(view, true) },
  { key: "ArrowUp", run: (view) => enterTable(view, false) || overFence(view, false) },
  ...[
    { key: "Enter", change: endDraft, pass: true },
    { key: "Backspace", change: (state) => eraseBeside(state, false), pass: true },
    { key: "Delete", change: (state) => eraseBeside(state, true), pass: true },
    ...KEYS,
  ].map(bound),
  { key: "Enter", run: insertNewlineContinueMarkupCommand({ nonTightLists: false }) },
  {
    key: "Backspace",
    run: (view) =>
      !isInBlock(view.state, view.state.selection.main.head) && deleteMarkupBackward(view),
  },
];

const ALL_KEYS = [...keys, ...standardKeymap];

/** What the keys of Helix do in a note, and not in a cell. */
/** Checks or unchecks the task the caret is in (FR-69); any other line stays as it is. */
function changeTask(view) {
  const change = toggleTask(view.state, caretOf(view.state));
  if (change) {
    view.dispatch(change);
  }
  return true;
}

const inNote = (helix) => ({
  enter: changeTask,
  up(view) {
    collapse(view);
    runKey(ALL_KEYS, "ArrowUp", view);
  },
  down(view) {
    collapse(view);
    runKey(ALL_KEYS, "ArrowDown", view);
  },
  undo,
  redo,
  /** As Enter at the end of the line, but for leaving an item with no text. */
  open(view) {
    const { to, isBare } = lineOfCaret(view.state);
    helix.go(false);
    if (isBare) {
      const selection = { anchor: to + 1 };
      const changes = { from: to, insert: "\n" };
      view.dispatch({ changes, selection, userEvent: "input", scrollIntoView: true });
    } else {
      view.dispatch({ selection: { anchor: to } });
      runKey(ALL_KEYS, "Enter", view);
    }
  },
});

/** Where a note never seen is. */
const START = { pos: 0, offset: 0 };
/** The room kept over and under a match, clear of the search bar, in pixels. */
const MATCH_MARGIN = 80;

/**
 * The notes of every tab, one of them on screen. Each keeps its own undo
 * history, caret and scroll (FR-29).
 *
 * A note is `state`, the library's; `place`, where it was left, and `zoom`;
 * `saved`, the text on disk, or null when there is none; `sent`, the texts sent
 * to be saved with no answer yet, oldest first; and `modified`, as last told.
 */
export class Editor {
  /**
   * @param {HTMLElement} parent where it goes
   * @param {{ styleNonce: string, openLink: (address: string) => void,
   *   onModified: (id: number, modified: boolean) => void, onChange: () => void,
   *   t: (key: string, values?: object) => string, menu: import("./menu.js").Menu,
   *   shortcuts: import("../lib/shortcuts.js").Shortcut[],
   *   blockNames: Record<string, string[]>, onMode: (normal: boolean) => void,
   *   pickImage: () => void,
   *   actions: { next: () => void, previous: () => void, find: () => void } }} options `styleNonce` lets the
   *   library's own styles in, under the page's policy; `onModified` is told
   *   when a note gets unsaved changes, or has none left; `onChange`, when what
   *   the note on screen has or what is selected in it changes; `onMode`, when
   *   notes go to NORMAL or leave it, whose keys do `actions` outside the note;
   *   `pickImage` asks for an image to put in it
   */
  constructor(parent, options) {
    const {
      styleNonce,
      openLink,
      onModified,
      onChange,
      t,
      menu,
      shortcuts,
      blockNames,
      pickImage,
    } = options;
    /** Where images being dragged over the note would go. */
    this.dropMark = document.createElement("div");
    this.dropMark.className = "drop-mark";
    this.dropMark.hidden = true;
    parent.after(this.dropMark);
    this.helix = new Helix(options.actions, (normal) => {
      this.helix.sync(this.page);
      options.onMode(normal);
    });
    const { helix } = this;
    this.t = t;
    this.onModified = onModified;
    this.notes = new Map();
    this.shown = null;
    /** The folder of the note on screen, or null while it is hidden. */
    this.place = null;
    /** What is being looked for (FR-11), whichever note is on screen. */
    this.query = "";
    this.page = new Columns(parent, (docChanged) => {
      const note = this.notes.get(this.shown);
      if (note) {
        note.state = this.page.state;
        if (docChanged) {
          this.compare(this.shown);
        }
        onChange();
      }
    });
    const drawn = drawing(styleNonce, t);
    const keysFor = (runs) =>
      Object.entries(runs).flatMap(([id, run]) =>
        editorKeys(shortcuts, id).map((key) => ({ key, run })),
      );
    const formats = Object.fromEntries(
      Object.entries(FORMATS).map(([id, change]) => [
        id,
        (view) => {
          // The marks are put around the caret, or the link's address waits to be written.
          if (helix.normal && (view.state.selection.main.empty || id === "link")) {
            helix.go(false);
          }
          return bound({ change }).run(view);
        },
      ]),
    );
    const moves = { half_down: halfScreen(helix, true), half_up: halfScreen(helix, false) };
    this.extensions = [
      noteLanguage,
      noteFolder,
      frozen,
      drawn,
      this.page.extensions,
      tableRules,
      finding,
      matches,
      drawnTables({
        t,
        menu,
        openLink,
        helix,
        extensions: [
          drawn,
          drawSelection(),
          links(openLink),
          Prec.high(keymap.of(keysFor(formats))),
          keymap.of(standardKeymap),
        ],
        keys: keysFor({ undo, redo, ...moves }),
      }),
      helix.extensions(inNote(helix)),
      blockMenu(t, blockNames, pickImage),
      history(),
      drawSelection(),
      EditorView.contentAttributes.of(() => ({ "aria-label": t("note.label") })),
      renumbering,
      caretBounds,
      Prec.high(
        keymap.of([...keysFor({ ...formats, task: changeTask, undo, redo, ...moves }), ...keys]),
      ),
      keymap.of(standardKeymap),
      EditorView.inputHandler.of((view, from, to, inserted) => {
        const change = typed(view.state, from, to, inserted);
        if (change) {
          view.dispatch(change, { scrollIntoView: true });
        }
        return Boolean(change);
      }),
      links(openLink),
    ];
    this.blank = this.stateOf("");
    this.page.show(this.blank, START, 0);
  }

  focus() {
    this.page.sync(true);
  }

  /** A note holding `text`, with nothing to undo. */
  stateOf(text) {
    return EditorState.create({ doc: text, extensions: this.extensions });
  }

  /** The note in `state`, never seen before, as it is on disk. */
  add(id, state) {
    this.notes.set(id, {
      state,
      place: START,
      zoom: 0,
      saved: state.doc,
      sent: [],
      modified: false,
    });
  }

  /** The note of tab `id` is now `text`, from the disk, as if never seen before. */
  open(id, text) {
    this.add(id, this.stateOf(text));
    if (id === this.shown) {
      this.draw();
      this.settleIn();
    }
  }

  /** The text of the note of tab `id`. */
  textOf(id) {
    return this.notes.get(id).state.sliceDoc();
  }

  /** Shows the note of tab `id`, a new one when it was never seen, which is in `folder`. */
  show(id, folder) {
    if (id !== this.shown) {
      this.leave();
      if (!this.notes.has(id)) {
        this.add(id, this.blank);
      }
      this.shown = id;
      this.draw();
    }
    this.place = folder;
    this.settleIn();
  }

  /** Has the images of the note on screen read from the folder it is in. */
  settleIn() {
    if (this.page.state.field(noteFolder) !== this.place) {
      this.page.dispatch({ effects: setFolder.of(this.place) });
    }
  }

  /** Notes where the note on screen is. */
  leave() {
    const note = this.notes.get(this.shown);
    if (note) {
      note.place = this.page.top;
    }
  }

  draw() {
    const { state, place, zoom } = this.notes.get(this.shown);
    this.page.show(state, place, zoom);
    this.helix.sync(this.page);
    this.look(this.query);
  }

  /** Has the note of tab `id` only read, or no longer so (FR-79). */
  freeze(id, isIt) {
    const note = this.notes.get(id);
    if (note && note.state.field(frozen) !== isIt) {
      const change = { effects: setFrozen.of(isIt) };
      if (id === this.shown) {
        this.page.dispatch(change);
        this.page.sync(this.page.focused !== undefined);
      } else {
        note.state = note.state.update(change).state;
      }
    }
  }

  // Images (FR-86, FR-87)

  /** The view at the point `x`, `y` of the window. */
  viewAt(x, y) {
    const there = document.elementFromPoint(x, y);
    return this.page.views.find(({ dom }) => dom.contains(there));
  }

  /** Where in the note the point `x`, `y` of the window is, or null outside it. */
  placeAt(x, y) {
    const view = this.viewAt(x, y);
    return view ? view.posAtCoords({ x, y }, false) : null;
  }

  /** Marks where images dropped at the point `x`, `y` would go; takes the mark out when nowhere. */
  markDrop(x, y) {
    const at = this.placeAt(x, y);
    if (at === null) {
      this.unmarkDrop();
      return;
    }
    const view = this.viewAt(x, y);
    const { pos, table } = dropPlace(view.state, at);
    const row = table && rowsAt(view, table.from)?.at(-1);
    const place = row ?? view.coordsAtPos(pos, 1) ?? view.coordsAtPos(pos, -1);
    this.dropMark.hidden = !place;
    if (place) {
      this.dropMark.classList.toggle("under", Boolean(row));
      Object.assign(this.dropMark.style, {
        left: `${place.left}px`,
        top: `${row ? row.bottom : place.top}px`,
        width: row ? `${row.width}px` : "",
        height: row ? "" : `${place.bottom - place.top}px`,
      });
    }
  }

  unmarkDrop() {
    this.dropMark.hidden = true;
  }

  /** Puts in the note of tab `id` the images that came, or gives the one it had its new address. */
  bring({ id, at, address, names }) {
    const note = this.notes.get(id);
    if (!note) {
      return;
    }
    const { state } = note;
    let change;
    if (address !== null) {
      change = replaceAddress(state, at, address, names[0]);
    } else if (at === null && this.helix.normal && !openCell(state)) {
      change = pasted(state, markdownOf(names));
    } else {
      change = insertImages(state, names, at);
    }
    if (change && id === this.shown) {
      this.page.dispatch({ ...change, scrollIntoView: address === null });
    } else if (change) {
      const transaction = state.update(change);
      if (!isRefused(transaction)) {
        note.state = transaction.state;
        this.compare(id);
      }
    }
  }

  /** How each note is being read, to be brought back another day (FR-56). */
  views() {
    this.leave();
    return [...this.notes].map(([id, { state, place, zoom }]) => {
      const { anchor, head } = state.selection.main;
      const offset = Math.round(place.offset);
      return { id, view: { top: place.pos, offset, anchor, head, zoom } };
    });
  }

  /** Takes the note of tab `id` back to how it was read, as far as it still can be. */
  restore(id, { top, offset, anchor, head, zoom }) {
    const note = this.notes.get(id);
    const { length } = note.state.doc;
    const selection = { anchor: Math.min(anchor, length), head: Math.min(head, length) };
    note.state = note.state.update({ selection }).state;
    note.place = { pos: Math.min(top, length), offset };
    note.zoom = zoom;
  }

  // Zoom (FR-35)

  get zoom() {
    return this.notes.get(this.shown)?.zoom ?? 0;
  }

  setZoom(zoom) {
    this.notes.get(this.shown).zoom = zoom;
    this.page.zoomTo(zoom);
  }

  // Finding (FR-11)

  /** Looks for `query` in the note on screen, and in those shown after it. */
  look(query) {
    this.query = query;
    if (this.page.state.field(finding).query !== query) {
      this.page.dispatch({ effects: search.of(query) });
    }
  }

  /** The place in the note the search starts from. */
  get searchStart() {
    return this.page.state.selection.main.from;
  }

  /** Goes to the first match from `pos` on, or back to `pos` when there is none. */
  findFrom(pos) {
    this.goToMatch(matchFrom(this.page.state, pos) ?? { from: pos, to: pos });
  }

  findNext(forward) {
    const match = nextMatch(this.page.state, forward);
    if (match) {
      this.goToMatch(match);
    }
  }

  goToMatch({ from, to }) {
    const range = EditorSelection.range(from, to);
    this.page.dispatch({
      selection: { anchor: from, head: to },
      effects: EditorView.scrollIntoView(range, { yMargin: MATCH_MARGIN }),
      userEvent: "select.search",
    });
    this.page.chaseCaret(MATCH_MARGIN);
  }

  get matchCount() {
    return countOf(this.t, this.page.state);
  }

  get selectedText() {
    return selectedText(this.page.state);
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
        effects: setFrozen.of(false),
      };
      if (id === this.shown) {
        this.page.dispatch(change);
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
   * @param {(key: string) => string} t
   */
  constructor(parent, styleNonce, t) {
    this.extensions = [
      noteLanguage,
      drawing(styleNonce, t),
      tables,
      drawnTables(null),
      EditorState.readOnly.of(true),
      EditorView.editable.of(false),
    ];
    this.view = new EditorView({ parent, extensions: this.extensions });
    scroller(this.view.scrollDOM);
  }

  /** Shows `text`, of a note in `folder`. */
  show(text, folder) {
    const extensions = [...this.extensions, noteFolder.init(() => folder)];
    this.view.setState(EditorState.create({ doc: text, extensions }));
    this.view.scrollDOM.scrollTop = 0;
  }
}
