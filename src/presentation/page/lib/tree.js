// The note manager's decisions, apart from the DOM: which rows show, in what
// order, and what a drag or a key leads to (FR-22 to FR-24, FR-50 to FR-54).
//
// Everything goes by its path from the notes folder, which is "" itself.

import { find } from "./search.js";

/**
 * @typedef {{ path: string, name: string, folder: boolean, others: boolean }} Entry
 *   as Rust sends it
 * @typedef {Entry & { depth: number, open: boolean, dim: boolean,
 *   match: { from: number, to: number } | null }} Row an entry on screen:
 *   `dim` when it only leads to what the search found
 */

/** The folder `path` is in. */
export function parentOf(path) {
  return path.slice(0, Math.max(0, path.lastIndexOf("/")));
}

/** The folder something new goes in with `row` selected, or with nothing (FR-71). */
export function homeFor(row) {
  if (!row) {
    return "";
  }
  return row.folder ? row.path : parentOf(row.path);
}

/** Whether `path` is `folder` or inside it. */
export function isWithin(path, folder) {
  return folder === "" || path === folder || path.startsWith(`${folder}/`);
}

/** Every folder that leads to `path`, the outermost first. */
export function leadingTo(path) {
  const parts = path.split("/").slice(0, -1);
  return parts.map((_, index) => parts.slice(0, index + 1).join("/"));
}

/** Where `path` is once `from` is at `to`. */
export function moved(path, from, to) {
  return from !== "" && isWithin(path, from) ? to + path.slice(from.length) : path;
}

/** The entries by the folder they are in, folders first, then by name (FR-23). */
function families(entries, compare) {
  const families = new Map();
  for (const entry of entries) {
    const parent = parentOf(entry.path);
    if (!families.has(parent)) {
      families.set(parent, []);
    }
    families.get(parent).push(entry);
  }
  for (const family of families.values()) {
    family.sort((a, b) => b.folder - a.folder || compare(a.name, b.name));
  }
  return families;
}

/**
 * The rows on screen, from top to bottom.
 * @param {Entry[]} entries
 * @param {{ open: Set<string>, query: string, flipped: Set<string>,
 *   compare: (a: string, b: string) => number }} view `open` is the folders
 *   open; while there is a `query`, the folders that lead to what it finds are
 *   open instead, but for those `flipped`, which are the other way round
 * @returns {Row[]}
 */
export function rowsOf(entries, { open, query, flipped, compare }) {
  const children = families(entries, compare);
  const searching = query.trim() !== "";
  const leads = new Set();
  const matches = new Map();
  if (searching) {
    for (const { path, name } of entries) {
      const match = find(name, query);
      if (match) {
        matches.set(path, match);
        for (const folder of leadingTo(path)) {
          leads.add(folder);
        }
      }
    }
  }
  const rows = [];
  const add = (folder, depth, all) => {
    for (const entry of children.get(folder) ?? []) {
      const { path } = entry;
      const match = matches.get(path) ?? null;
      if (!all && !match && !leads.has(path)) {
        continue;
      }
      const isOpen =
        entry.folder && (searching ? leads.has(path) !== flipped.has(path) : open.has(path));
      rows.push({ ...entry, depth, open: isOpen, match, dim: searching && !match });
      if (isOpen) {
        // Opened by hand, a folder shows all it has.
        add(path, depth + 1, !leads.has(path));
      }
    }
  };
  add("", 0, !searching);
  return rows;
}

/** The mark of `row` (FR-31): "dot", "ring" for a closed folder, or null. */
export function markOf(row, modified) {
  if (!row.folder) {
    return modified.has(row.path) ? "dot" : null;
  }
  const inside = [...modified].some((path) => isWithin(path, row.path));
  return inside && !row.open ? "ring" : null;
}

/**
 * The path of the row after `path`, or before it when `by` is -1 and not 1,
 * held at either end; the first when it is not there.
 */
export function step(rows, path, by) {
  const at = rows.findIndex((row) => row.path === path);
  const to = Math.min(Math.max(at + by, 0), rows.length - 1);
  return rows[to]?.path ?? null;
}

/** The first row the search found, or the first of all. */
export function firstOf(rows) {
  return (rows.find(({ match }) => match) ?? rows[0])?.path ?? null;
}

/**
 * The folder that what is dragged goes to, over the row `index`: the folder
 * there, or the one the note there is in; the notes folder past the last row.
 * Null when it cannot go there: a folder does not go into itself.
 */
export function targetOf(rows, dragged, index) {
  const row = rows[index];
  if (!row) {
    return "";
  }
  if (row.path === dragged) {
    return parentOf(dragged);
  }
  const folder = row.folder ? row.path : parentOf(row.path);
  return isWithin(folder, dragged) ? null : folder;
}

/** The rows of `folder`, itself included: the first, and how many. */
export function stretchOf(rows, folder) {
  const inside = rows.filter(({ path }) => isWithin(path, folder));
  return { from: rows.indexOf(inside[0]), count: inside.length };
}

/** What goes with `folder` when it is deleted: its notes, and whether other files do. */
export function contentsOf(entries, folder) {
  const inside = entries.filter(({ path }) => isWithin(path, folder));
  return {
    notes: inside.filter((entry) => !entry.folder).length,
    others: inside.some(({ others }) => others),
  };
}
