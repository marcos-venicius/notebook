// How the note at the top of the website writes itself (FR-65), as Notebook
// shows one being typed: the marks are there while the caret is in them, and
// what they mean shows at once. docs/dom/demo.js draws it.

/** How long each key takes, and what some of them take besides, in milliseconds. */
export const KEY = 42;
const PAUSES = { " ": 24, ",": 120, ".": 160, ";": 160 };

/**
 * A line of the note, as it would be typed.
 * @typedef {{ lead: string, pieces: { text: string, open: string, close: string }[] }} Line
 *   `lead` is what makes the line a heading or a task; `open` and `close`, the
 *   marks around a piece of its text
 */

/** What is typed for `line`, whole. */
export const sourceOf = ({ lead, pieces }) =>
  lead + pieces.map(({ open, text, close }) => open + text + close).join("");

/**
 * What shows of `line` once `count` of its characters are typed, with the
 * caret after them.
 * @param {Line} line
 * @param {number} count
 * @returns {{ isFormed: boolean, parts: { piece: number, text: string, isMark: boolean }[] }}
 *   `isFormed`, whether it is a heading or a task already; each part is of the
 *   piece it is styled as, or -1 for text as it was typed
 */
export function typed(line, count) {
  const isFormed = count >= line.lead.length;
  if (!isFormed) {
    return { isFormed, parts: [{ piece: -1, text: line.lead.slice(0, count), isMark: false }] };
  }
  const parts = [];
  let left = count - line.lead.length;
  for (const [piece, { open, text, close }] of line.pieces.entries()) {
    if (left <= 0) {
      break;
    }
    const source = open + text + close;
    if (left < source.length) {
      parts.push({ piece: -1, text: source.slice(0, left), isMark: false });
    } else if (left === source.length && open !== "") {
      parts.push(
        { piece: -1, text: open, isMark: true },
        { piece, text, isMark: false },
        { piece: -1, text: close, isMark: true },
      );
    } else {
      parts.push({ piece, text, isMark: false });
    }
    left -= source.length;
  }
  return { isFormed, parts };
}

/** How long to wait after typing `key`. */
export const waitAfter = (key) => KEY + (PAUSES[key] ?? 0);

/** How many words `text` has, as the status line counts them. */
export const wordsIn = (text) => text.match(/[\p{L}\p{N}]+/gu)?.length ?? 0;
