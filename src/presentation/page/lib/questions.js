// What the manager's dialogs say: deleting (FR-24), and a name that is taken
// (FR-52).

/**
 * @typedef {{ title: string, text: string,
 *   buttons: { label: string, action: string | null, primary: boolean }[] }} Question
 *   the button whose action is null only closes it
 */

/**
 * Asks whether to delete a note or a folder.
 * @param {(key: string, values?: object) => string} t
 * @param {{ name: string, folder: boolean }} entry
 * @param {{ notes: number, others: boolean }} contents what goes with a folder
 * @returns {Question}
 */
export function deleteQuestion(t, { name, folder }, { notes, others }) {
  const sentences = [];
  if (!folder) {
    sentences.push(t("delete.note"));
  } else if (notes === 0) {
    sentences.push(t("delete.folder"));
  } else if (notes === 1) {
    sentences.push(t("delete.folder_one"));
  } else {
    sentences.push(t("delete.folder_many", { count: notes }));
  }
  if (folder && others) {
    sentences.push(t("delete.others"));
  }
  return {
    title: t("delete.title", { name }),
    text: sentences.join(" "),
    buttons: [
      { label: t("delete.cancel"), action: null, primary: false },
      { label: t("delete.delete"), action: "delete", primary: true },
    ],
  };
}

/**
 * Says that `name` is taken in `place`. A note can be replaced; a folder never.
 * @param {(key: string, values?: object) => string} t
 * @param {{ name: string, folder: boolean, place: string, moving: boolean }} taken
 *   `moving` when it was moved there, and not renamed
 * @returns {Question}
 */
export function takenQuestion(t, { name, folder, place, moving }) {
  if (folder) {
    return {
      title: t("taken.folder", { name, place }),
      text: moving ? t("taken.move_folder") : t("taken.rename_folder"),
      buttons: [{ label: t("taken.ok"), action: null, primary: true }],
    };
  }
  return {
    title: t("taken.note", { name, place }),
    text: t("taken.replace_text"),
    buttons: [
      { label: t("taken.replace"), action: "replace", primary: false },
      { label: t("taken.cancel"), action: null, primary: true },
    ],
  };
}
