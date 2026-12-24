// The shortcuts of ../shortcuts.json: the key press each one is, and the keys
// the editor ties to those that work in a note.

/** @typedef {{ id: string, keys: string[], note?: boolean }} Shortcut */

/**
 * The key an event is for. WebKitGTK calls Tab with Shift "Unidentified"; its
 * place on the keyboard, in `code`, still names it.
 * @param {{ key: string, code?: string }} event
 */
export function keyOf({ key, code }) {
  return key === "Unidentified" && code ? code : key;
}

/** What `event` pressed, as the list writes it. */
function comboOf(event) {
  const key = keyOf(event);
  // Shift is part of how a sign such as + is typed, and does not count.
  const isSign = !/[\p{L}\s]/u.test(key);
  return [
    event.ctrlKey && "Ctrl",
    event.altKey && "Alt",
    event.shiftKey && !isSign && "Shift",
    key === " " ? "Space" : key.length === 1 ? key.toUpperCase() : key,
  ]
    .filter(Boolean)
    .join("+");
}

/**
 * The action a key press asks for, of those that work anywhere in the window.
 * @param {Shortcut[]} shortcuts
 * @param {{ key: string, code?: string, ctrlKey: boolean, shiftKey: boolean,
 *   altKey: boolean, metaKey: boolean }} event
 * @returns {string | undefined}
 */
export function actionOf(shortcuts, event) {
  const combo = comboOf(event);
  return event.metaKey
    ? undefined
    : shortcuts.find(({ note, keys }) => !note && keys.includes(combo))?.id;
}

/** The keys of the action `id`, as the help and the tooltips show them. */
export function keysOf(shortcuts, id) {
  return shortcuts.find((shortcut) => shortcut.id === id).keys;
}

/**
 * The keys of the action `id`, as the editor's library writes them.
 * @returns {string[]}
 */
export function editorKeys(shortcuts, id) {
  return keysOf(shortcuts, id).map((combo) => {
    const parts = combo.replace("Ctrl", "Mod").split("+");
    const key = parts.at(-1);
    return [...parts.slice(0, -1), key.length === 1 ? key.toLowerCase() : key].join("-");
  });
}
