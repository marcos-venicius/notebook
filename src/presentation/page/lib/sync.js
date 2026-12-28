// What the settings say about the sync (FR-77), and what can be done there.

const ACTIONS = {
  off: [["sync.connect", "connect"]],
  waiting: [["close.cancel", "cancel_connect"]],
  on: [["sync.disconnect", "disconnect"]],
  again: [
    ["sync.sign_in", "connect"],
    ["sync.disconnect", "disconnect"],
  ],
};

/**
 * @param {{state: "off" | "waiting" | "on" | "again", email: string?, kept: boolean,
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
