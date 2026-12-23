// Bold, italic, underline and links on the selection (FR-05, FR-06), and
// what typing turns into a block (FR-03).

import { EditorSelection } from "../vendor/codemirror.js";
import { nodesIn, underlinesIn } from "./note.js";

const MARKS = {
  bold: ["**", "**"],
  italic: ["*", "*"],
  underline: ["<u>", "</u>"],
};
const NODES = { bold: "StrongEmphasis", italic: "Emphasis", link: "Link" };

/** What stands before a line's text: quote, list and heading marks. */
const BLOCK_MARKS = /(?:\s*(?:>|(?:[-+*]|\d{1,9}[.)]|#{1,6}|\[[ xX]\])(?=\s)))*\s*/;

/** The stretches of `kind` that touch `from` to `to`, with and without marks. */
function stretches(state, kind, from, to) {
  if (kind === "underline") {
    const line = state.doc.lineAt(from);
    return underlinesIn(state, line.from, line.to).filter((s) => s.from <= to && s.to >= from);
  }
  return nodesIn(state, NODES[kind], from, to).map((node) => {
    const [open, close] = node.getChildren(kind === "link" ? "LinkMark" : "EmphasisMark");
    return { from: node.from, innerFrom: open.to, innerTo: close.from, to: node.to };
  });
}

/**
 * `segment` cut where another format starts or ends inside it, since the
 * marks of two formats cannot cross.
 */
function uncrossed(state, kind, segment) {
  let pieces = [segment];
  for (const other of ["bold", "italic", "underline", "link"].filter((one) => one !== kind)) {
    for (const stretch of stretches(state, other, segment.from, segment.to)) {
      pieces = pieces.flatMap((piece) => cut(piece, stretch));
    }
  }
  return pieces.map(({ from, to }) => trimmed(state, from, to)).filter(Boolean);
}

/** `piece` in the parts before, inside and after `stretch`, when they cross. */
function cut(piece, { from, innerFrom, innerTo, to }) {
  if (from >= piece.from && to <= piece.to) {
    return [piece];
  }
  return [
    { from: piece.from, to: Math.min(piece.to, from) },
    { from: Math.max(piece.from, innerFrom), to: Math.min(piece.to, innerTo) },
    { from: Math.max(piece.from, to), to: piece.to },
  ];
}

/** `from` to `to` without the spaces at its ends, or null when nothing is left. */
function trimmed(state, from, to) {
  const text = state.sliceDoc(from, to);
  const start = from + text.length - text.trimStart().length;
  const end = from + text.trimEnd().length;
  return start < end ? { from: start, to: end } : null;
}

/** The text selected in each line, since a format never goes over a line. */
function segments(state, { from, to }) {
  const found = [];
  for (let n = state.doc.lineAt(from).number; n <= state.doc.lineAt(to).number; n++) {
    const line = state.doc.line(n);
    const text = line.from + line.text.match(BLOCK_MARKS)[0].length;
    const segment = trimmed(state, Math.max(from, text), Math.min(to, line.to));
    if (segment) {
      found.push(segment);
    }
  }
  return found;
}

/** Applies `kind` to the selection, or removes it where all of it has it. */
export function toggle(state, kind) {
  const { main } = state.selection;
  return main.empty ? toggleAtCaret(state, kind, main.head) : toggleSelected(state, kind, main);
}

function toggleSelected(state, kind, main) {
  const selected = segments(state, main).flatMap((part) => uncrossed(state, kind, part));
  const parts = selected.map(({ from, to }) => {
    const near = stretches(state, kind, from, to);
    // Marks at the ends of the selection count as selected text.
    const start = Math.max(from, ...near.filter((s) => s.from <= from).map((s) => s.innerFrom));
    const end = Math.min(to, ...near.filter((s) => s.to >= to).map((s) => s.innerTo));
    const has = near.some((s) => s.innerFrom <= start && s.innerTo >= end);
    return { near, from: start, to: end, has };
  });
  if (parts.length === 0) {
    return null;
  }
  const remove = parts.every((part) => part.has);
  const [open, close] = MARKS[kind];
  const changes = parts.flatMap(({ near, from, to }) => {
    const pieces = remove
      ? near.flatMap((s) => [
          ...uncrossed(state, kind, { from: s.innerFrom, to: from }),
          ...uncrossed(state, kind, { from: to, to: s.innerTo }),
        ])
      : [
          {
            from: Math.min(from, ...near.map((s) => s.innerFrom)),
            to: Math.max(to, ...near.map((s) => s.innerTo)),
          },
        ];
    return [
      ...near.flatMap((s) => [
        { from: s.from, to: s.innerFrom },
        { from: s.innerTo, to: s.to },
      ]),
      ...pieces.flatMap((piece) => [
        { from: piece.from, insert: open },
        { from: piece.to, insert: close },
      ]),
    ];
  });
  return around(state, changes, parts[0].from, parts.at(-1).to);
}

/** `changes`, with the text from `from` to `to` left selected without its marks. */
function around(state, changes, from, to) {
  const set = state.changes(changes);
  return {
    changes: set,
    selection: EditorSelection.single(set.mapPos(from, 1), set.mapPos(to, -1)),
    userEvent: "input",
  };
}

function toggleAtCaret(state, kind, pos) {
  const [open, close] = MARKS[kind];
  const inside = stretches(state, kind, pos, pos).at(-1);
  if (inside) {
    const { from, innerFrom, innerTo, to } = inside;
    return {
      changes: [
        { from, to: innerFrom },
        { from: innerTo, to },
      ],
      userEvent: "input",
    };
  }
  if (kind !== "underline" && isBetween(state, kind, pos)) {
    return {
      changes: { from: pos - open.length, to: pos + close.length },
      userEvent: "input",
    };
  }
  return {
    changes: { from: pos, insert: open + close },
    selection: { anchor: pos + open.length },
    userEvent: "input",
  };
}

/** Whether `pos` is between the stars of `kind` with nothing in them yet. */
function isBetween(state, kind, pos) {
  const line = state.doc.lineAt(pos);
  const before = line.text.slice(0, pos - line.from);
  const after = line.text.slice(pos - line.from);
  const stars = Math.min(before.match(/\**$/)[0].length, after.match(/\**/)[0].length);
  return kind === "bold" ? stars > 1 : stars % 2 === 1;
}

/** Makes the selection a link and goes to its address, or removes the link there. */
export function toggleLink(state) {
  const { main } = state.selection;
  const link = nodesIn(state, "Link", main.from, main.to).find((node) => node.getChild("URL"));
  if (link) {
    const [open, close] = link.getChildren("LinkMark");
    return {
      changes: [
        { from: open.from, to: open.to },
        { from: close.from, to: link.to },
      ],
      userEvent: "input",
    };
  }
  const part = main.empty ? main : segments(state, main)[0];
  if (!part) {
    return null;
  }
  return {
    changes: [
      { from: part.from, insert: "[" },
      { from: part.to, insert: "]()" },
    ],
    selection: { anchor: main.empty ? part.from + 1 : part.to + 3 },
    userEvent: "input",
  };
}

/** The address of the link at `pos`, or null (FR-08). */
export function linkAt(state, pos) {
  const link = nodesIn(state, "Link", pos, pos).find((node) => node.getChild("URL"));
  const url = link?.getChild("URL");
  return url ? state.sliceDoc(url.from, url.to).replace(/^<|>$/g, "") : null;
}

/**
 * What typing `text` at the caret does besides typing it: `[ ] ` starts a
 * task, and the last `-` of `---` leaves the paragraph above it a paragraph
 * instead of making it a heading.
 */
export function typed(state, from, to, text) {
  const line = state.doc.lineAt(from);
  if (from !== to || from !== line.to) {
    return null;
  }
  const start = line.text.match(/(?: {0,3}> ?)*/)[0].length;
  const own = line.text.slice(start);
  if (text === " " && /^\[[ xX]\]$/.test(own)) {
    const at = line.from + start;
    return {
      changes: [
        { from: at, insert: "- " },
        { from, insert: " " },
      ],
      selection: { anchor: from + 3 },
      userEvent: "input.type",
    };
  }
  if (
    text === "-" &&
    own === "--" &&
    nodesIn(state, "SetextHeading2", line.from, line.to).length > 0
  ) {
    const insert = `${line.text.slice(0, start).trimEnd()}\n`;
    return {
      changes: [
        { from: line.from, insert },
        { from, insert: "-" },
      ],
      selection: { anchor: from + insert.length + 1 },
      userEvent: "input.type",
    };
  }
  return null;
}
