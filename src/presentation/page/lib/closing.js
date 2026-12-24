// What the question about closing notes with unsaved changes says (FR-55).

/**
 * The question about `names`, the notes with unsaved changes: its text, the
 * notes listed under it (none when there is one, named in the text), and what
 * its buttons say.
 * @param {(key: string, values?: object) => string} t
 * @param {string[]} names
 */
export function closeQuestion(t, names) {
  if (names.length === 1) {
    return {
      text: t("close.text_one", { name: names[0] }),
      list: [],
      save: t("close.save_one"),
      discard: t("close.discard_one"),
    };
  }
  return {
    text: t("close.text"),
    list: names,
    save: t("close.save"),
    discard: t("close.discard"),
  };
}
