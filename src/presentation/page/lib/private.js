// Locked notes (FR-70). This hides a note from who is looking, and protects
// nothing: the word is the same for all, and the screen says it.

/** What is typed to see a locked note, in every language. */
export const WORD = "unlock";

/** Whether `text`, as typed, asks to see the note. */
export const isWord = (text) => text.trim().toLowerCase() === WORD;
