// The menus: what they offer, in the manager (FR-23) and in a table (FR-18),
// and where they open.

/**
 * What a right click offers on `entry`, or on the empty area when it is null.
 * Each group is set apart from the next.
 * @param {(key: string) => string} t
 * @param {{ folder: boolean, locked: boolean } | null} entry
 * @returns {{ label: string, action: string, keys: string }[][]}
 */
export function menuOf(t, entry) {
  if (!entry) {
    return [
      [
        { label: t("manager.new_note"), action: "new_note", keys: "a" },
        { label: t("manager.new_folder"), action: "new_folder", keys: "d" },
      ],
    ];
  }
  const first = entry.folder
    ? [
        { label: t("manager.new_note_here"), action: "new_note", keys: "a" },
        { label: t("manager.new_folder_here"), action: "new_folder", keys: "d" },
      ]
    : [{ label: t("manager.open"), action: "open", keys: "Enter" }];
  const rename = { label: t("manager.rename"), action: "rename", keys: "F2" };
  const last = [{ label: t("manager.delete"), action: "delete", keys: "Delete" }];
  return entry.folder ? [first, [rename], last] : [[...first, rename, lockItem(t, entry)], last];
}

/** What makes a note private, or no longer so (FR-70). */
const lockItem = (t, { locked }) => ({
  label: locked ? t("private.unlock") : t("private.lock"),
  action: "lock",
  keys: "",
});

/**
 * What a right click offers on a tab (FR-27). What would do nothing is greyed,
 * so that the menu keeps its shape wherever it opens.
 * @param {(key: string) => string} t
 * @param {{ path: string | null, folder: string, locked: boolean, modified: boolean }[]} list
 *   every tab
 * @param {number} index the tab the menu is for
 * @param {string} keys those that close the tab on screen
 */
export function tabMenuOf(t, list, index, keys) {
  const tab = list[index];
  const alone = list.length === 1;
  // Closing the only tab, with nothing in it, would leave one like it.
  const isNew = tab.path === null && tab.folder === "";
  const isBare = alone && isNew && !tab.modified;
  const item = (action, disabled, keys = "") => ({
    label: t(`tabs.menu.${action}`),
    action,
    keys,
    disabled,
  });
  return [
    [
      item("this", isBare, keys),
      item("others", alone),
      item("right", index === list.length - 1),
      item("left", index === 0),
      item("all", isBare),
    ],
    // A note with no file in the notes folder cannot be private (FR-70).
    [{ ...lockItem(t, tab), disabled: tab.path === null }],
  ];
}

/** What a right click offers on a cell of a table. */
export function tableMenuOf(t) {
  const item = (action, label) => ({ label, action, keys: "" });
  return [
    [
      item("row_above", t("table.row_above")),
      item("row_below", t("table.row_below")),
      item("column_left", t("table.column_left")),
      item("column_right", t("table.column_right")),
    ],
    [item("align", t("table.align"))],
    [item("delete_row", t("table.delete_row")), item("delete_column", t("table.delete_column"))],
  ];
}

/** What "Align column" offers next, with the side the column has now marked. */
export function alignMenuOf(t, side) {
  const item = (action, label) => ({ label, action, keys: action === side ? "✓" : "" });
  return [
    [
      item("left", t("table.left")),
      item("center", t("table.center")),
      item("right", t("table.right")),
    ],
  ];
}

/**
 * Where a menu goes so that all of it is in the window: from the pointer, to
 * the other side of it when there is no room, and never past the window's start.
 * @param {number} at the pointer, along one side of the window
 * @param {number} size the menu's, along the same side
 * @param {number} room the window's
 */
export function placed(at, size, room) {
  return at + size <= room ? at : Math.max(0, at - size);
}

/**
 * Where the menu of blocks goes: under the line, or over it when there is no room.
 * @param {{ top: number, bottom: number }} line
 * @param {number} size the menu's height
 * @param {number} room the window's
 */
export function besideLine({ top, bottom }, size, room) {
  const gap = 6;
  return bottom + gap + size <= room ? bottom + gap : Math.max(0, top - gap - size);
}
