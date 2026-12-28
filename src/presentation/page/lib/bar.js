// The bar over a note, which says that its file changed on disk (FR-34), that it
// changed on another computer (FR-79) or that something failed: what it says and the buttons it has.

/** Whether the note of `tab` is not to be edited, until the one of Drive takes its place. */
export const isFrozen = ({ notice }) => notice === "elsewhere" || notice === "coming";

/**
 * @param {(key: string) => string} t
 * @param {{ notice: string | null, modified: boolean }} tab what Rust says of it
 * @param {string | undefined} failure what failed last, already in words
 * @returns {{ text: string, buttons: { action: string, label: string }[],
 *   close: string | null } | null} what its × does, if it has one; or null
 *   when there is nothing to say
 */
export function barOf(t, { notice, modified }, failure) {
  if (failure !== undefined) {
    return { text: failure, buttons: [], close: "forget" };
  }
  if (notice === "elsewhere") {
    return {
      text: t("bar.elsewhere"),
      buttons: [{ action: "take", label: t("bar.reload") }],
      close: null,
    };
  }
  if (notice === "coming") {
    return { text: t("bar.coming"), buttons: [], close: null };
  }
  if (notice === "gone") {
    return { text: t("bar.gone"), buttons: [], close: "keep" };
  }
  if (notice !== "changed") {
    return null;
  }
  if (modified) {
    return {
      text: t("bar.changed_modified"),
      buttons: [
        { action: "reload", label: t("bar.reload_discard") },
        { action: "keep", label: t("bar.keep") },
      ],
      close: null,
    };
  }
  return {
    text: t("bar.changed"),
    buttons: [{ action: "reload", label: t("bar.reload") }],
    close: "keep",
  };
}
