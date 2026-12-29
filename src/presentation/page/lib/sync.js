// What the settings say about the sync (FR-77), and what can be done there.

const ACTIONS = {
  off: [["sync.connect", "connect"]],
  waiting: [["close.cancel", "cancel_connect"]],
  asking: [
    ["sync.accept", "accept"],
    ["close.cancel", "cancel_connect"],
  ],
  on: [["sync.disconnect", "disconnect"]],
  again: [
    ["sync.connect", "connect"],
    ["sync.disconnect", "disconnect"],
  ],
};

/**
 * @param {{state: "off" | "waiting" | "asking" | "on" | "again", email: string?, kept: boolean,
 *   problem: string?, reason: string?}} sync as Rust tells it
 * @returns what is said, each as a key of the translation files and its values, and the
 *   buttons, each with the message it sends
 */
export function syncView({ state, email, kept, problem, reason }) {
  let note = null;
  if (problem !== null) {
    note = { key: `sync.${problem}`, values: { reason } };
  } else if (!kept) {
    note = { key: "sync.not_kept", values: {} };
  }
  return {
    text: { key: `sync.${state}`, values: { email } },
    note,
    isProblem: problem !== null,
    buttons: ACTIONS[state].map(([key, type]) => ({ key, type })),
  };
}

/**
 * What the cloud in the top bar says, or null for none: it shows only while the notes here and
 * in Drive are not the same.
 *
 * @param {string?} state how the sync is, as `syncView` takes it
 * @param {{state: string, reason: string?}} standing how the notes are, as Rust tells it
 */
export function cloudView(state, standing) {
  if (state === "again") {
    return { key: "sync.cloud.again", values: {}, isProblem: true };
  }
  if (state !== "on" || standing.state === "same") {
    return null;
  }
  return {
    key: `sync.cloud.${standing.state}`,
    values: { reason: standing.reason },
    isProblem: standing.state !== "sending",
  };
}
