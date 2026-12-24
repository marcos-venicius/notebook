// The keys of Helix in NORMAL (section 11 of REQUIREMENTS.md): what each one
// is for, and what those that do not depend on the screen do to a note or to a
// table's cell. The caret is over a character there, not between two; with
// something selected it is over the last one, on the side that moves.

import { EditorSelection, EditorState, findClusterBreak } from "../vendor/codemirror.js";
import { blockAt, eraseCode } from "./code.js";
import { withMarks } from "./format.js";
import { lookOf } from "./look.js";
import { isNormal } from "./mode.js";
import { eraseBeside, tableAt, tables } from "./table.js";

const ACTIONS = new Map([
  ["h", "left"],
  ["j", "down"],
  ["k", "up"],
  ["l", "right"],
  ["w", "nextWord"],
  ["b", "previousWord"],
  ["i", "insert"],
  ["a", "append"],
  ["o", "open"],
  ["d", "erase"],
  ["y", "copy"],
  ["p", "paste"],
  ["x", "lines"],
  ["v", "select"],
  ["u", "undo"],
  ["U", "redo"],
  ["/", "find"],
  ["gg", "first"],
  ["ge", "last"],
  ["gh", "lineStart"],
  ["gl", "lineEnd"],
  ["gs", "lineText"],
  ["gn", "next"],
  ["gp", "previous"],
  ["miw", "word"],
  ["maw", "wordAround"],
]);
const STARTS = new Set(["g", "m", "mi", "ma"]);
const PAIRS = ["()", "[]", "{}", "<>"];
const NO_PAIR = /[\p{L}\p{N}\s]/u;

/**
 * What `key` does after the keys `before` it.
 * @returns {{ pending: string, action: string | null }} `pending` is what the
 *   next key comes after; `action` is null while there is nothing to do
 */
export function press(before, key) {
  const keys = before + key;
  if (STARTS.has(keys)) {
    return { pending: keys, action: null };
  }
  const isPair = before === "mi" && !NO_PAIR.test(key);
  return { pending: "", action: ACTIONS.get(keys) ?? (isPair ? "pair" : null) };
}

/** The end of the character at `pos`, or `pos` itself at the end of a line. */
function after({ doc }, pos) {
  const line = doc.lineAt(pos);
  return line.from + findClusterBreak(line.text, pos - line.from);
}

/** Where the caret can be in `line`: over each character that shows, and at its end. */
function stopsIn(state, line) {
  const hidden = new Set();
  for (const { kind, from, to } of lookOf(state, [line])) {
    for (let pos = from; kind !== "style" && pos < Math.min(to, line.to); pos += 1) {
      hidden.add(pos);
    }
  }
  const { text } = line;
  const stops = [];
  for (let at = 0; at < text.length; at = findClusterBreak(text, at)) {
    if (!hidden.has(line.from + at)) {
      stops.push(line.from + at);
    }
  }
  return [...stops, line.to];
}

/** `pos`, or the first place after it where the caret can be. */
const restAt = (state, pos) => stopsIn(state, state.doc.lineAt(pos)).find((stop) => stop >= pos);

/** The place the caret is over, with what is selected going from `anchor` to `head`. */
function overOf(state, { anchor, head }) {
  if (head <= anchor) {
    return restAt(state, head);
  }
  const line = state.doc.lineAt(head);
  return head === line.from
    ? head - 1
    : line.from + findClusterBreak(line.text, head - line.from, false);
}

/** The place the caret is over. */
export const caretOf = (state) => overOf(state, state.selection.main);

/** What the caret is over: a character, or nothing at the end of a line. */
export function underCaret(state) {
  const from = caretOf(state);
  return { from, to: after(state, from) };
}

const goingTo = (anchor, head = anchor) => ({
  selection: { anchor, head },
  userEvent: "select",
});

/** The line above or under `line`, over the fence that closes a block, as up and down go; or null. */
function lineBeside(state, line, forward) {
  const { doc } = state;
  const by = forward ? 1 : -1;
  for (let next = line.number + by; next > 0 && next <= doc.lines; next += by) {
    const beside = doc.line(next);
    if (!blockAt(state, beside.to)?.isClose(beside)) {
      return beside;
    }
  }
  return null;
}

/** The place of `line` that is the first one coming from the line before it, or from the one after. */
const enter = (state, line, forward) => goingTo(forward ? stopsIn(state, line)[0] : line.to);

/** A character to the side, or null past the ends of the text. */
function aside(state, forward) {
  const at = caretOf(state);
  const line = state.doc.lineAt(at);
  const stops = stopsIn(state, line);
  const stop = forward ? stops.find((one) => one > at) : stops.findLast((one) => one < at);
  if (stop !== undefined) {
    return goingTo(stop);
  }
  const beside = lineBeside(state, line, forward);
  return beside && enter(state, beside, forward);
}

/** A place in the line of the caret, which `pick` takes from those there are. */
const inLine = (pick) => (state) => {
  const stops = stopsIn(state, state.doc.lineAt(caretOf(state)));
  return goingTo(pick(stops, state));
};

const lineOf = (number) => (state) => goingTo(stopsIn(state, state.doc.line(number(state)))[0]);

const KINDS = [/\s/, /[\p{L}\p{N}_]/u];
const SPACE = 0;

/** The characters over `stops`, each with its kind: a space, one of a word or a sign. */
const charactersAt = (state, stops) =>
  stops.slice(0, -1).map((from) => {
    const to = after(state, from);
    const text = state.sliceDoc(from, to);
    return { from, to, kind: KINDS.findIndex((kind) => kind.test(text)) };
  });

/** From `index` to the last character that way of the same kind, with nothing hidden between. */
function reach(characters, index, by) {
  let at = index;
  const goesOn = () => {
    const [left, right] = [characters[Math.min(at, at + by)], characters[Math.max(at, at + by)]];
    return left?.kind === right?.kind && left.to === right.from;
  };
  while (goesOn()) {
    at += by;
  }
  return at;
}

/** The word under the caret; `around`, with the spaces after it, or before when there are none. */
const word = (around) => (state) => {
  const at = caretOf(state);
  const characters = charactersAt(state, stopsIn(state, state.doc.lineAt(at)));
  const index = characters.findIndex(({ from }) => from === at);
  const isSpace = (n) => characters[n]?.kind === SPACE;
  if (index < 0 || isSpace(index)) {
    return null;
  }
  let first = reach(characters, index, -1);
  let last = reach(characters, index, 1);
  if (around && isSpace(last + 1)) {
    last = reach(characters, last + 1, 1);
  } else if (around && isSpace(first - 1)) {
    first = reach(characters, first - 1, -1);
  }
  return goingTo(characters[first].from, characters[last].to);
};

/** Whether a word, or signs in a row, start at `index`. */
function startsWord(characters, index) {
  const [before, here] = [characters[index - 1], characters[index]];
  return here.kind !== SPACE && (before?.kind !== here.kind || before.to !== here.from);
}

/**
 * Selects up to the start of the next word, or back to that of the one before.
 * A caret already at the edge of a word leaves what it is over out, and one with
 * no more text that way goes on to the next line that has some.
 */
const toWord = (forward) => (state) => {
  const at = caretOf(state);
  let line = state.doc.lineAt(at);
  let characters = charactersAt(state, stopsIn(state, line));
  const here = characters.findIndex(({ from }) => from >= at);
  const index = here < 0 ? characters.length : here;
  let first;
  if (forward) {
    first = characters[index + 1] && startsWord(characters, index + 1) ? index + 1 : index;
  } else {
    first = characters[index] && !startsWord(characters, index) ? index : index - 1;
  }
  const isOver = forward ? index >= characters.length - 1 : first < 0;
  if (isOver) {
    do {
      line = lineBeside(state, line, forward);
      if (!line) {
        return null;
      }
      if (tableOver(state, line.from)) {
        return enter(state, line, forward);
      }
      characters = charactersAt(state, stopsIn(state, line));
    } while (characters.length === 0);
    first = forward ? 0 : characters.length - 1;
  }
  let last = first;
  if (forward) {
    while (characters[last + 1] && !startsWord(characters, last + 1)) {
      last += 1;
    }
    return goingTo(characters[first].from, characters[last].to);
  }
  while (last > 0 && !startsWord(characters, last)) {
    last -= 1;
  }
  return goingTo(characters[first].to, characters[last].from);
};

/** The table `pos` is in, in a note; a cell has none. */
const tableOver = (state, pos) => (state.field(tables, false) ? tableAt(state, pos) : null);

/** The lines from that of `from` to that of `to`, with their ends; tables and blocks of code are whole. */
function wholeLines(state, from, to) {
  const { doc } = state;
  let first = doc.lineAt(tableOver(state, from)?.from ?? from);
  let last = doc.lineAt(tableOver(state, to)?.to ?? to);
  const below = blockAt(state, last.to);
  if (below && first.number <= below.first) {
    last = doc.line(below.last);
  }
  const above = blockAt(state, first.to);
  if (above && (last.number > above.last || above.isClose(last))) {
    first = doc.line(above.first);
  }
  return goingTo(first.from, Math.min(last.to + 1, doc.length));
}

/** Selects the whole lines of what is selected; once they are, the next one too. */
function lines(state) {
  const { main } = state.selection;
  const isIt = ({ selection: { anchor, head } }) => anchor === main.from && head === main.to;
  const at = caretOf(state);
  const these = main.empty ? wholeLines(state, at, at) : wholeLines(state, main.from, main.to - 1);
  if (!isIt(these)) {
    return these;
  }
  const more = wholeLines(state, main.from, main.to);
  return isIt(more) ? null : more;
}

/** Where in `text`, from `at` on that way, what is opened and closed inside is over; or -1. */
function edgeOf(text, at, by, [own, other]) {
  let deep = 0;
  for (let n = at; text[n] !== undefined; n += by) {
    if (text[n] === own) {
      if (deep === 0) {
        return n;
      }
      deep -= 1;
    } else if (text[n] === other) {
      deep += 1;
    }
  }
  return -1;
}

/** Inside the brackets around the caret, or the closest pair of a sign that is its own pair, in the line. */
function pair(state, sign) {
  const at = caretOf(state);
  const brackets = PAIRS.find((one) => one.includes(sign));
  let start = 0;
  let from;
  let to;
  if (brackets) {
    const [open, close] = brackets;
    const text = state.sliceDoc();
    from = edgeOf(text, text[at] === close ? at - 1 : at, -1, [open, close]);
    to = edgeOf(text, from + 1, 1, [close, open]);
  } else {
    const line = state.doc.lineAt(at);
    start = line.from;
    const before = line.text.slice(0, at - start);
    const rest = line.text.slice(at - start);
    from = before.lastIndexOf(sign);
    // Over the sign itself, there is no telling which side it is.
    to = rest.startsWith(sign) || !rest.includes(sign) ? -1 : before.length + rest.indexOf(sign);
  }
  return Math.min(from, to) < 0 ? null : goingTo(start + from + sign.length, start + to);
}

/** Deletes the selection, or what the caret is over; at the end of a line, joins the next one. */
function erase(state) {
  const { main } = state.selection;
  const { from, to } = main.empty ? underCaret(state) : main;
  if (from < to) {
    return { changes: withMarks(state, { from, to }), userEvent: "delete.selection" };
  }
  const inNote = state.field(tables, false) !== undefined;
  const change = inNote ? (eraseBeside(state, true) ?? eraseCode(state, true)) : null;
  const joins = from < state.doc.length;
  return (
    change ?? (joins ? { changes: { from, to: from + 1 }, userEvent: "delete.forward" } : null)
  );
}

/**
 * Puts `text` after the selection, or after what the caret is over, and selects
 * it; whole lines go under the line. A cell takes it as one line.
 */
export function pasted(state, text) {
  const { doc, selection } = state;
  const { main } = selection;
  const isCell = state.field(tables, false) === undefined;
  const lines = text.replace(/\r\n?/g, "\n");
  let insert = isCell ? lines.replace(/\s*\n\s*$/, "").replace(/\s*\n\s*/g, " ") : lines;
  let from = main.empty ? underCaret(state).to : main.to;
  let start = from;
  if (insert === "") {
    return null;
  }
  if (insert.endsWith("\n")) {
    const line = doc.lineAt(main.empty ? from : main.to - 1);
    from = Math.min(line.to + 1, doc.length);
    start = from;
    if (line.to === doc.length) {
      insert = `\n${insert.slice(0, -1)}`;
      start += 1;
    }
  }
  return {
    changes: { from, insert },
    selection: { anchor: start, head: from + insert.length },
    userEvent: "input.paste",
  };
}

/**
 * What the actions that need no screen do, each as a function from a state,
 * and the key, to a change; or to null when there is nothing to do.
 */
export const CHANGES = {
  left: (state) => aside(state, false),
  right: (state) => aside(state, true),
  first: lineOf(() => 1),
  last: lineOf(({ doc }) => doc.lines),
  lineStart: inLine((stops) => stops[0]),
  lineEnd: inLine((stops) => stops.at(-2) ?? stops[0]),
  lineText: inLine(
    (stops, state) =>
      charactersAt(state, stops).find(({ kind }) => kind !== SPACE)?.from ?? stops[0],
  ),
  nextWord: toWord(true),
  previousWord: toWord(false),
  word: word(false),
  wordAround: word(true),
  pair,
  lines,
  erase,
  insert: (state) =>
    goingTo(state.selection.main.empty ? caretOf(state) : state.selection.main.from),
  append: (state) =>
    goingTo(state.selection.main.empty ? underCaret(state).to : state.selection.main.to),
};

/** The motions, which extend the selection in SELECT, each with whether it goes forward. */
export const MOTIONS = {
  left: false,
  right: true,
  up: false,
  down: true,
  previousWord: false,
  nextWord: true,
  first: false,
  last: true,
  lineStart: false,
  lineEnd: true,
  lineText: false,
};

/** Where a motion in SELECT starts: the caret, or the side of the table it is over, which is whole. */
export function startOf(state, forward) {
  const at = caretOf(state);
  const table = tableOver(state, at);
  return table ? table[forward ? "to" : "from"] : at;
}

/** Past what is over `pos`, the end of a line included. */
function past(state, pos) {
  const end = after(state, pos);
  return end === pos ? Math.min(pos + 1, state.doc.length) : end;
}

/** The selection from the character it starts at to the one at `pos`, both in it. */
export function extendTo(state, pos, goalColumn) {
  const { anchor, head } = state.selection.main;
  const to = restAt(state, pos);
  // Going back, what it starts at is the one before its end.
  const start = overOf(state, { anchor: head, head: anchor });
  const range =
    to < start
      ? EditorSelection.range(past(state, start), to, goalColumn)
      : EditorSelection.range(start, past(state, to), goalColumn);
  return { selection: EditorSelection.create([range]), userEvent: "select" };
}

/** What a motion that needs no screen does in SELECT; or null when there is nowhere to go. */
export function extend(state, action) {
  const from = startOf(state, MOTIONS[action]);
  const start = state.update({ selection: { anchor: from } }).state;
  const change = CHANGES[action](start);
  return change && extendTo(state, overOf(state, change.selection));
}

/** Where the line under that of the caret is to start, and whether its own has no text. */
export function lineOfCaret(state) {
  const line = state.doc.lineAt(caretOf(state));
  const hasText = charactersAt(state, stopsIn(state, line)).some(({ kind }) => kind !== SPACE);
  return { to: line.to, isBare: !hasText && !blockAt(state, line.to) };
}

/** Keeps the caret off what is hidden in NORMAL, going on the way it was going. */
export const visibleCaret = EditorState.transactionFilter.of((transaction) => {
  const { startState, state } = transaction;
  const { empty, head } = state.selection.main;
  if (!isNormal(state) || !empty) {
    return transaction;
  }
  const rest = restAt(state, head);
  if (rest === head) {
    return transaction;
  }
  const before = startState.selection.main.head;
  const isStuck = !transaction.docChanged && head < before && rest >= before;
  const anchor = isStuck ? (aside(state, false)?.selection.anchor ?? rest) : rest;
  return [transaction, { selection: { anchor }, sequential: true }];
});
