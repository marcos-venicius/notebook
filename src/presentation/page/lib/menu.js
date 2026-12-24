// The manager's menu: what it offers (FR-23), how the keys go through it and
// where it opens.

/**
 * What a right click offers on `entry`, or on the empty area when it is null.
 * Each group is set apart from the next.
 * @param {(key: string) => string} t
 * @param {{ folder: boolean } | null} entry
 * @returns {{ label: string, action: string, keys: string }[][]}
 */
export function menuOf(t, entry) {
  if (!entry) {
    return [
      [
        { label: t("manager.new_note"), action: "new_note", keys: "" },
        { label: t("manager.new_folder"), action: "new_folder", keys: "" },
      ],
    ];
  }
  const first = entry.folder
    ? [
        { label: t("manager.new_note_here"), action: "new_note", keys: "" },
        { label: t("manager.new_folder_here"), action: "new_folder", keys: "" },
      ]
    : [{ label: t("manager.open"), action: "open", keys: "Enter" }];
  const rename = { label: t("manager.rename"), action: "rename", keys: "F2" };
  const last = [{ label: t("manager.delete"), action: "delete", keys: "Delete" }];
  return entry.folder ? [first, [rename], last] : [[...first, rename], last];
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
