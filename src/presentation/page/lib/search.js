// Finding notes and folders by name, ignoring case and accents (FR-25, FR-54).

/** The letters of `text` as they are compared, each with where it came from. */
export function folded(text) {
  let letters = "";
  const from = [];
  let at = 0;
  for (const char of text) {
    const plain = char.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
    letters += plain;
    for (let n = 0; n < plain.length; n++) {
      from.push(at);
    }
    at += char.length;
  }
  from.push(at);
  return { letters, from };
}

/**
 * Where `query` is in `name`.
 * @param {string} name
 * @param {string} query
 * @returns {{ from: number, to: number } | null} the stretch of `name`, empty
 *   for an empty query, or null when it is not there
 */
export function find(name, query) {
  const { letters, from } = folded(name);
  const wanted = folded(query.trim()).letters;
  const at = letters.indexOf(wanted);
  return at < 0 ? null : { from: from[at], to: from[at + wanted.length] };
}

/**
 * The notes `query` finds: first those whose name starts with it, then those
 * with a word that does, then the others, and by name among equals.
 * @template {{ name: string, path: string }} T
 * @param {T[]} notes
 * @param {string} query
 * @param {(a: string, b: string) => number} compare
 * @returns {(T & { match: { from: number, to: number } })[]}
 */
export function ranked(notes, query, compare) {
  const rank = ({ name, match: { from } }) => {
    if (from === 0) {
      return 0;
    }
    return /[\p{L}\p{N}]/u.test(name[from - 1]) ? 2 : 1;
  };
  return notes
    .map((note) => ({ ...note, match: find(note.name, query) }))
    .filter(({ match }) => match !== null)
    .sort((a, b) => rank(a) - rank(b) || compare(a.name, b.name) || compare(a.path, b.path));
}
