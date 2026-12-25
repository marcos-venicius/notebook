// What the question about closing or exporting notes with unsaved changes says
// (FR-55, FR-75).

/**
 * The question about `names`, the notes with unsaved changes: its title, its text, the
 * notes listed under it (none when there is one, named in the text), and what
 * its buttons say.
 * @param {(key: string, values?: object) => string} t
 * @param {string[]} names
 * @param {boolean} exporting whether they are to be exported, and not closed
 */
export function closeQuestion(t, names, exporting) {
  if (exporting) {
    return {
      title: t("close.export_title"),
      text: names.length === 1 ? t("close.text_one", { name: names[0] }) : t("close.text"),
      list: names.length === 1 ? [] : names,
      save: t("close.save_export"),
      discard: t("close.discard_export"),
    };
  }
  if (names.length === 1) {
    return {
      title: t("close.title"),
      text: t("close.text_one", { name: names[0] }),
      list: [],
      save: t("close.save_one"),
      discard: t("close.discard_one"),
    };
  }
  return {
    title: t("close.title"),
    text: t("close.text"),
    list: names,
    save: t("close.save"),
    discard: t("close.discard"),
  };
}
