// The columns a note flows into when it is far enough away (FR-37): how many
// fit, and where one ends so that no line is cut in two.

/** The narrowest a column gets, the room between two and beside them all, in em. */
const WIDTH = 28;
const GAP = 4;
const MARGIN = 2.2;

/**
 * How many columns fit in a page `width` pixels wide, and how wide each is.
 * There is only one at 100% or closer, however wide the page, and in full
 * width (FR-60).
 * @param {number} width
 * @param {number} em the size of the text, in pixels
 * @param {number} zoom in steps from 100%
 * @param {boolean} wide whether notes are in full width
 */
export function columnsIn(width, em, zoom, wide) {
  const room = width - 2 * MARGIN * em;
  const fit = Math.floor((room + GAP * em) / ((WIDTH + GAP) * em));
  const count = zoom < 0 && !wide ? Math.max(1, fit) : 1;
  return { count, width: (room - (count - 1) * GAP * em) / count };
}

/**
 * Where to end a column so that nothing in `parts`, lines of text or rows of
 * a table, is cut: the lowest end of a part at or over `limit` that is inside
 * no other. Null when there is none.
 * @param {{ top: number, bottom: number }[]} parts
 * @param {number} limit
 */
export function cutOf(parts, limit) {
  // Two parts of a line may be a little apart, such as a raised mark.
  const slack = 3;
  const ends = parts
    .map(({ bottom }) => bottom)
    .filter(
      (end) =>
        end <= limit && !parts.some(({ top, bottom }) => top < end - slack && bottom > end + slack),
    );
  return ends.length > 0 ? Math.max(...ends) : null;
}
