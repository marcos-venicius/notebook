// The keys that work anywhere in the window. The editor's own are in keys.js.

const SHORTCUTS = {
  "Ctrl+N": "new",
  "Ctrl+T": "new",
  "Ctrl+ ": "open",
  "Ctrl+Shift+E": "manager",
  "Ctrl+S": "save",
  "Ctrl+W": "close",
  "Ctrl+Tab": "next",
  "Ctrl+Shift+Tab": "previous",
};

/**
 * The key an event is for. WebKitGTK calls Tab with Shift "Unidentified"; its
 * place on the keyboard, in `code`, still names it.
 * @param {{ key: string, code?: string }} event
 */
export function keyOf({ key, code }) {
  return key === "Unidentified" && code ? code : key;
}

/**
 * What a key press asks for, or undefined when it is not a shortcut.
 * @param {{ key: string, code?: string, ctrlKey: boolean, shiftKey: boolean,
 *   altKey: boolean, metaKey: boolean }} event
 * @returns {string | undefined}
 */
export function actionOf(event) {
  if (!event.ctrlKey || event.altKey || event.metaKey) {
    return undefined;
  }
  const key = keyOf(event);
  const combo = `Ctrl+${event.shiftKey ? "Shift+" : ""}${key.length === 1 ? key.toUpperCase() : key}`;
  return Object.hasOwn(SHORTCUTS, combo) ? SHORTCUTS[combo] : undefined;
}
