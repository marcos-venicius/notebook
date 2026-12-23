// The editor: the only module that draws with the library (NFR-08). The rules
// are in lib/; here they meet the screen, the keyboard and the mouse.

import { linkAt, typed } from "../lib/format.js";
import { KEYS } from "../lib/keys.js";
import { renumber, snap, toggleTask } from "../lib/lists.js";
import { lookOf } from "../lib/look.js";
import { noteLanguage } from "../lib/note.js";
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
        if (event.button === 0) {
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

const ownKeys = KEYS.map(({ key, change, pass = false }) => ({
  key,
  run(view) {
    const spec = change(view.state);
    if (spec) {
      view.dispatch(spec, { scrollIntoView: true });
    }
    // A key of ours does nothing else, unless it is one that types.
    return Boolean(spec) || !pass;
  },
}));

/** Moves the page and the caret half a screen, together (FR-57). */
function halfScreen(forward) {
  return (view) => {
    const distance = view.scrollDOM.clientHeight / 2;
    const { main } = view.state.selection;
    const { head } = view.moveVertically(main, forward, distance);
    view.dispatch({ selection: { anchor: head }, userEvent: "select" });
    view.scrollDOM.scrollTop += forward ? distance : -distance;
    return true;
  };
}

const keys = [
  ...ownKeys,
  { key: "Mod-d", run: halfScreen(true) },
  { key: "Mod-u", run: halfScreen(false) },
  { key: "Mod-z", run: undo, shift: redo },
  { key: "Mod-y", run: redo },
  { key: "Enter", run: insertNewlineContinueMarkupCommand({ nonTightLists: false }) },
  { key: "Backspace", run: deleteMarkupBackward },
];

/** The editor of one note. */
export class Editor {
  /**
   * @param {HTMLElement} parent where it goes
   * @param {string} text the note
   * @param {{ label: string, styleNonce: string, openLink: (address: string) => void }} options
   *   `styleNonce` lets the library's own styles in, under the page's policy
   */
  constructor(parent, text, { label, styleNonce, openLink }) {
    this.view = new EditorView({
      parent,
      state: EditorState.create({
        doc: text,
        extensions: [
          // Any `\r` in the text stays there (FR-12).
          EditorState.lineSeparator.of("\n"),
          history(),
          drawSelection(),
          EditorView.lineWrapping,
          EditorView.cspNonce.of(styleNonce),
          EditorView.contentAttributes.of({ "aria-label": label }),
          noteLanguage,
          look,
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
          }),
        ],
      }),
    });
  }

  focus() {
    this.view.focus();
  }

  /** The note's text, to be saved. */
  text() {
    return this.view.state.sliceDoc();
  }
}
