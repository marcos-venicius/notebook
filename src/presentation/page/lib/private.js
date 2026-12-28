// Private notes (FR-70). This hides a note from who is looking, and protects
// nothing. Whether a note is private (`locked`) and whether it shows now
// (`hidden`) are two things, each with its own control.

/** How long Alt+L or the button is held for a private note to show, in milliseconds. */
export const HOLD = 1000;

/** How long a private note goes on showing with nothing done in it, in milliseconds. */
export const IDLE = 5 * 60 * 1000;

/**
 * What is done when a note is asked to become private, or to stop being so.
 * One that is hidden stays private: otherwise a click would show it.
 * @param {{ path: string | null, locked: boolean }} note
 * @param {{ path: string | null, hidden: boolean }[]} tabs
 * @returns {"toggle" | "show_first" | "no_file"}
 */
export function lockStep({ path, locked }, tabs) {
  if (!path) {
    return "no_file";
  }
  const shows = tabs.some((tab) => tab.path === path && !tab.hidden);
  return locked && !shows ? "show_first" : "toggle";
}

/**
 * What Alt+L does to the note on screen.
 * @param {{ locked: boolean, hidden: boolean }} tab
 * @returns {"hold" | "hide" | null}
 */
export function revealStep({ locked, hidden }) {
  if (hidden) {
    return "hold";
  }
  return locked ? "hide" : null;
}

/**
 * When each private note that shows was last used, to hide it again. The times
 * are the clock's, so that those the computer spends asleep count.
 */
export class Uses {
  constructor() {
    /** @type {Map<number, number>} */
    this.last = new Map();
  }

  /** Takes the tabs as they are now: one that begins to show starts to count. */
  keep(tabs, now) {
    const shown = tabs.filter(({ locked, hidden }) => locked && !hidden);
    this.last = new Map(shown.map(({ id }) => [id, this.last.get(id) ?? now]));
  }

  /** Counts the time of a tab from the start again, unless it is already over. */
  touch(id, now) {
    if (this.last.has(id) && !this.due(now).includes(id)) {
      this.last.set(id, now);
    }
  }

  /** The tabs to hide. */
  due(now) {
    return [...this.last].filter(([, last]) => now - last >= IDLE).map(([id]) => id);
  }
}
