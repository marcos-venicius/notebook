// NORMAL, INSERT and SELECT (section 11 of REQUIREMENTS.md): takes the keys in the note
// and in a table's cell, and draws the caret as a block. What the keys do is in
// ../lib/helix.js. There is one mode for the whole app;
// SELECT is NORMAL with motions that extend the selection.

import {
  CHANGES,
  caretOf,
  extend,
  extendTo,
  MOTIONS,
  pasted,
  press,
  startOf,
  underCaret,
  visibleCaret,
} from "../lib/helix.js";
import { isNormal, normal, setNormal } from "../lib/mode.js";
import { keyOf } from "../lib/shortcuts.js";
import {
  EditorSelection,
  EditorView,
  keymap,
  layer,
  Prec,
  RectangleMarker,
} from "../vendor/codemirror.js";

/** Those that would change the text, and do not in NORMAL. */
const IDLE = ["Enter", "Backspace", "Delete", "Tab"];
const ARROWS = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

/** The motions that go on past the end of a cell. */
const BEYOND = ["left", "right", "previousWord", "nextWord"];

/**
 * What is selected in NORMAL, as wide as the text: the library's own goes into
 * the margins too, where a line that is all selected leaves a piece beside the next.
 */
const chosen = layer({
  above: false,
  class: "chosen-layer",
  update: ({ docChanged, selectionSet, startState, state }) =>
    docChanged || selectionSet || isNormal(startState) !== isNormal(state),
  markers(view) {
    const { main } = view.state.selection;
    if (!isNormal(view.state) || main.empty) {
      return [];
    }
    const { left, right } = view.contentDOM.getBoundingClientRect();
    const { paddingLeft, paddingRight } = getComputedStyle(view.contentDOM);
    const origin = view.scrollDOM.getBoundingClientRect().left - view.scrollDOM.scrollLeft;
    const start = left + Number.parseFloat(paddingLeft) - origin;
    const end = right - Number.parseFloat(paddingRight) - origin;
    return RectangleMarker.forRange(view, "cm-selectionBackground", main).flatMap((piece) => {
      const from = Math.max(piece.left, start);
      const width = Math.min(piece.left + (piece.width ?? 0), end) - from;
      return width > 0
        ? [new RectangleMarker("cm-selectionBackground", from, piece.top, width, piece.height)]
        : [];
    });
  },
});

/** The caret in NORMAL, under the character it is over, so that no text moves for it. */
const block = layer({
  above: false,
  class: "cm-block-layer",
  update: ({ docChanged, selectionSet, focusChanged, startState, state }) =>
    docChanged || selectionSet || focusChanged || isNormal(startState) !== isNormal(state),
  markers(view) {
    const { state } = view;
    if (!isNormal(state) || !view.hasFocus) {
      return [];
    }
    const { from, to } = underCaret(state);
    if (from < to) {
      return RectangleMarker.forRange(view, "block-caret", EditorSelection.range(from, to));
    }
    return RectangleMarker.forRange(view, "block-caret", EditorSelection.cursor(from)).map(
      ({ left, top, height }) =>
        new RectangleMarker("block-caret", left, top, view.defaultCharacterWidth, height),
    );
  },
});

/** With something selected, up and down go from the character the caret is over. */
export function collapse(view) {
  if (!view.state.selection.main.empty) {
    view.dispatch({ selection: { anchor: caretOf(view.state) }, userEvent: "select" });
  }
}

/** The selection of SELECT once the caret goes up or down, a line or `distance` pixels. */
export function extendRows(view, forward, distance) {
  const { state } = view;
  const { goalColumn } = state.selection.main;
  const from = EditorSelection.cursor(startOf(state, forward), 0, undefined, goalColumn);
  const to = view.moveVertically(from, forward, distance);
  return extendTo(state, to.head, to.goalColumn);
}

/** Does what `key` is for in `bindings`, the first of them that has a use for it. */
export const runKey = (bindings, key, view) =>
  bindings.some((binding) => binding.key === key && binding.run?.(view));

export class Helix {
  /**
   * @param {{ next: () => void, previous: () => void, find: () => void }} actions
   *   what the keys do outside the note
   * @param {(normal: boolean) => void} onMode told when the mode changes; SELECT is NORMAL too
   */
  constructor(actions, onMode) {
    this.actions = actions;
    this.onMode = onMode;
    this.isOn = false;
    this.normal = false;
    /** Whether it is SELECT. */
    this.selecting = false;
    /** Whether what is being pasted is for `p`. */
    this.pasting = false;
    /** The keys pressed so far of one that takes several. */
    this.pending = "";
  }

  /** Gives the notes the keys of Helix, starting in NORMAL, or takes them out. */
  use(isOn) {
    if (isOn !== this.isOn) {
      this.isOn = isOn;
      this.go(isOn);
    }
  }

  go(toNormal, selecting = false) {
    this.pending = "";
    this.normal = toNormal;
    this.selecting = selecting;
    this.onMode(toNormal);
  }

  /** Esc: back to NORMAL, or no longer waiting for the next key; says whether it was for that. */
  escape() {
    if (!this.isOn || (this.normal && !this.selecting && this.pending === "")) {
      return false;
    }
    this.go(true);
    return true;
  }

  /**
   * What gives a view the modes.
   * @param {Record<string, (view: EditorView) => void>} own what the actions do
   *   that depend on the view being a note or a cell; `beyond` is told which way
   *   there is no more text, when going to that side, and `enter` is for that key
   * @param {() => boolean} starts whether the view starts in NORMAL
   */
  extensions(own, starts = () => this.normal) {
    return [
      normal.init(starts),
      visibleCaret,
      block,
      chosen,
      EditorView.editorAttributes.compute([normal], (state) => ({
        class: isNormal(state) ? "normal" : "",
      })),
      Prec.highest([
        EditorView.domEventHandlers({
          keydown: (event, view) => this.normal && this.keydown(event, view, own),
          // An accent and the key after it, such as those that make a quote.
          compositionend: ({ data }, view) => {
            if (this.normal) {
              for (const key of data) {
                this.press(view, key, own);
              }
            }
          },
          paste: ({ clipboardData }, view) => {
            const change = this.pasting && pasted(view.state, clipboardData.getData("text/plain"));
            if (change) {
              view.dispatch(change, { scrollIntoView: true });
            }
            return this.pasting;
          },
          mouseup: (event, view) => this.normal && this.clicked(event, view),
        }),
        // What an accent shows before the key that follows it is no text either.
        EditorView.inputHandler.of(() => this.normal),
      ]),
      Prec.high(keymap.of([{ key: "Escape", run: () => this.escape() }])),
    ];
  }

  keydown(event, view, own) {
    const key = keyOf(event);
    const isPlain = !event.ctrlKey && !event.altKey && !event.metaKey;
    if (IDLE.includes(key)) {
      this.pending = "";
      if (key === "Enter" && !event.repeat) {
        own.enter?.(view);
      }
      return true;
    }
    if (isPlain && !event.shiftKey && ARROWS[key]) {
      this.pending = "";
      this.run(view, ARROWS[key], key, own);
      return true;
    }
    if (!isPlain || [...key].length > 1) {
      return false;
    }
    this.press(view, key, own);
    return true;
  }

  press(view, key, own) {
    const { pending, action } = press(this.pending, key);
    this.pending = pending;
    if (action) {
      this.run(view, action, key, own);
    }
  }

  /** Goes to SELECT, from what the caret is over when there is nothing selected; or out of it. */
  select(view) {
    this.go(true, !this.selecting);
    if (this.selecting && view.state.selection.main.empty) {
      view.dispatch(extendTo(view.state, caretOf(view.state)));
    }
  }

  /** Copies as Ctrl+C does what is selected, or what the caret is over. */
  copy(view) {
    const { main } = view.state.selection;
    const { from, to } = main.empty ? underCaret(view.state) : main;
    if (from < to) {
      if (main.empty) {
        // Only what is selected can be copied.
        view.dispatch({ selection: { anchor: from, head: to } });
      }
      document.execCommand("copy");
      if (main.empty) {
        view.dispatch({ selection: { anchor: from } });
      }
    }
    if (this.selecting) {
      this.go(true);
    }
  }

  /** Pastes after what is selected, or what the caret is over; only an event has what was copied. */
  paste() {
    this.pasting = true;
    document.execCommand("paste");
    this.pasting = false;
    if (this.selecting) {
      this.go(true);
    }
  }

  extend(view, action) {
    const isRow = action === "up" || action === "down";
    const change = isRow ? extendRows(view, MOTIONS[action]) : extend(view.state, action);
    if (change) {
      view.dispatch(change, { scrollIntoView: true });
    }
  }

  run(view, action, key, own) {
    if (action === "select") {
      this.select(view);
      return;
    }
    if (action === "copy") {
      this.copy(view);
      return;
    }
    if (action === "paste") {
      this.paste();
      return;
    }
    if (this.selecting && action in MOTIONS) {
      this.extend(view, action);
      return;
    }
    const change = own[action] ? null : CHANGES[action]?.(view.state, key);
    if (action === "insert" || action === "append") {
      // Out of NORMAL first: the marks beside the text are places to write in too.
      this.go(false);
    }
    if (action === "erase" && this.selecting) {
      this.go(true);
    }
    if (change) {
      view.dispatch(change, { scrollIntoView: true });
    } else if (own[action]) {
      own[action](view);
    } else if (BEYOND.includes(action)) {
      own.beyond?.(MOTIONS[action]);
    } else {
      this.actions[action]?.();
    }
  }

  /** A click is on the character under the pointer, not beside it. */
  clicked({ clientX, clientY }, view) {
    const { empty, head } = view.state.selection.main;
    const caret = view.coordsAtPos(head, -1);
    if (empty && caret && clientX < caret.left && clientY < caret.bottom && clientY > caret.top) {
      const change = CHANGES.left(view.state);
      const isSameLine = view.state.doc.lineAt(head).from <= (change?.selection.anchor ?? -1);
      if (isSameLine) {
        view.dispatch(change);
      }
    }
    return false;
  }

  /** Puts `view`, or all those of a note, in the mode there is. */
  sync(view) {
    if (isNormal(view.state) !== this.normal) {
      view.dispatch({ effects: setNormal.of(this.normal) });
    }
  }
}
