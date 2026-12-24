// Counting the words of a note (FR-39).

/**
 * What is in the file and is no text of the note: a block of code's fences,
 * with its language, addresses, marks, tags and an item's number.
 */
const NOT_TEXT =
  /^[ \t>]*(?:(?:[-+*]|\d+[.)])[ \t]+)*(?:`{3,}[^`\n]*|~{3,}.*)$|\]\([^)\n]*\)|\*|<[^>\n]*>|^[ \t>]*\d+[.)](?=\s)/gmu;
/** Letters and digits, with the signs that join them inside a word: `d'água`, `3,5`. */
const WORD = /[\p{L}\p{N}\p{M}]+(?:['’.,-][\p{L}\p{N}\p{M}]+)*/gu;

/**
 * How many words `text`, a note's, has.
 * @param {string} text
 */
export function wordsIn(text) {
  return (text.replace(NOT_TEXT, "").match(WORD) ?? []).length;
}
