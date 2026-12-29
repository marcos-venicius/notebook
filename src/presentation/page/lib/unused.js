// What the dialogs of cleaning unused images say (FR-88).

/** How much `bytes` are, in the units of files: "1.5 MB". */
export function sizeOf(bytes, language) {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte"];
  let size = bytes;
  let at = 0;
  while (size >= 1000 && at < units.length - 1) {
    size /= 1000;
    at += 1;
  }
  return new Intl.NumberFormat(language, {
    style: "unit",
    unit: units[at],
    maximumFractionDigits: 1,
  }).format(size);
}

/** A dialog that only says something. */
const saying = (t, title, text) => ({
  title,
  text,
  buttons: [{ label: t("taken.ok"), action: null, primary: true }],
});

/**
 * Says that Drive is being looked at first, which can be given up.
 * @param {(key: string) => string} t
 * @returns {import("./questions.js").Question}
 */
export const looking = (t) => ({
  title: t("clean.title"),
  text: t("clean.looking"),
  buttons: [{ label: t("close.cancel"), action: null, primary: true }],
});

/**
 * Says what no note has, and asks whether to clean it.
 * @param {(key: string, values?: object) => string} t
 * @param {{ count: number, size: number, recent: number }} unused how many images, their
 *   bytes, and how many more stay for having come in the last week
 * @param {string} language that of the interface
 * @returns {import("./questions.js").Question}
 */
export function unusedQuestion(t, { count, size, recent }, language) {
  const staying = [];
  if (recent > 0) {
    staying.push(t(recent === 1 ? "clean.recent_one" : "clean.recent_many", { count: recent }));
  }
  if (count === 0) {
    return saying(t, t("clean.title"), staying[0] ?? t("clean.none"));
  }
  const values = { count, size: sizeOf(size, language) };
  return {
    title: t("clean.title"),
    text: [t(count === 1 ? "clean.one" : "clean.many", values), ...staying].join(" "),
    buttons: [
      { label: t("close.cancel"), action: null, primary: false },
      { label: t("clean.clean"), action: "clean", primary: true },
    ],
  };
}

/**
 * Says how the cleaning went.
 * @param {(key: string, values?: object) => string} t
 * @param {{ type: string, count?: number, note?: string | null, reason?: string | null,
 *   drive?: boolean }} reply
 *   what Rust told
 * @returns {import("./questions.js").Question}
 */
export function cleaned(t, { type, count, note, reason, drive }) {
  if (type === "cleaned") {
    const text = count === 1 ? t("cleaned.one") : t("cleaned.many", { count });
    return saying(t, t("cleaned.title"), text);
  }
  if (drive) {
    const text = note === null ? t("not_cleaned.drive") : t("not_cleaned.elsewhere", { note });
    return saying(t, t("not_cleaned.title"), text);
  }
  const text =
    note === null ? t("not_cleaned.failed", { reason }) : t("not_cleaned.note", { note });
  return saying(t, t("not_cleaned.title"), text);
}
