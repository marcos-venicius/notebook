// What the dialogs of exporting and importing say (FR-75, FR-76).

/** What can be done with a file that has another in its place, as Rust names it. */
export const CHOICES = ["replace", "both", "current"];

/** What is chosen until the user says otherwise: it loses nothing. */
export const FIRST_CHOICE = "both";

/** The one choice given to all of `chosen`, or null when they differ. */
export function sharedChoice(chosen) {
  return new Set(chosen).size === 1 ? chosen[0] : null;
}

/**
 * Says how an export or an import went.
 * @param {(key: string, values?: object) => string} t
 * @param {{ type: string, path?: string, count?: number, why?: string, reason?: string }} reply
 *   what Rust told
 * @returns {import("./questions.js").Question}
 */
export function outcome(t, reply) {
  return {
    title: t(`${reply.type}.title`),
    text: textOf(t, reply),
    buttons: [{ label: t("taken.ok"), action: null, primary: true }],
  };
}

function textOf(t, { type, path, count, why, reason }) {
  switch (type) {
    case "exported":
      return t("exported.text", { path });
    case "not_exported":
      return t("not_exported.text", { reason });
    case "not_imported":
      return t(`not_imported.${why}`, { reason });
    default:
      return count > 1 ? t("imported.many", { count }) : t(`imported.${count}`);
  }
}
