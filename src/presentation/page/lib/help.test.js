import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { SUBJECTS, searchHelp, subjectsIn } from "./help.js";

const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url)));
const shortcuts = read("../shortcuts.json");
const languages = [read("../i18n/en-US.json"), read("../i18n/pt-BR.json")];

const WHOLE = `
Writing:
  Heading: [# ]
  List: [- ]
  Numbered list: [1. ]
  Task: [[ ] ] [Ctrl+Enter]
  Quote: [> ]
  Divider: [---]
  Bold: [**text**] [Ctrl+B]
  Italic: [*text*] [Ctrl+I]
  Underline: [Alt+U]
  Inline code: [\`text\`] [Ctrl+E]
  Link: [[text](address)] [Ctrl+K]
  Open a link: [Ctrl+click]
  Next item of the list: [Enter]
  Indent or outdent an item: [Tab] [Shift+Tab]
  Undo or redo: [Ctrl+Z] [Ctrl+Shift+Z] [Ctrl+Y]
  Copy, cut or paste: [Ctrl+C] [Ctrl+X] [Ctrl+V]
  Select all: [Ctrl+A]
Blocks and tables:
  Open the menu of blocks: [/]
  Choose and insert a block: [↓] [↑] [Enter]
  Code block: [\`\`\`] [Enter]
  Indent or outdent the code: [Tab] [Shift+Tab]
  Leave the code block: [↓]
  Insert a table: [/tabela] [/table]
  Go to another cell: [Tab] [Shift+Tab]
  Go down a cell or leave the table: [Enter] [Esc]
  Add a column or a row: [+ button]
  Align, insert or delete: [right click] [Shift+F10]
  First row of a table:
Images:
  Paste an image: [Ctrl+V]
  Drop image files on the note: [drag]
  Choose image files: [/imagem] [/image]
  Show an image by its address: [![ ]( )]
  See an image over the whole window: [click]
  Bring to Notebook: [pointer over it]
  Clean up unused images:
Notes and folders:
  Open or close the note manager: [Ctrl+Shift+E]
  Go to the manager, or back to the note: [Alt+E]
  New note: [Ctrl+N] [Ctrl+T]
  Open a note by its name: [Ctrl+Space]
  Go down or up in the manager: [j] [k]
  Open the note or the folder: [Enter]
  Search in the manager: [/]
  Rename: [r] [F2]
  Delete: [D] [Delete]
  Move: [drag]
  New note or new folder: [a] [d] [right click]
  Make a note private, or no longer so: [right click]
  Show or hide a private note: [Alt+L]
  When the name is taken:
  Folder changed by another program:
Tabs:
  New tab: [Ctrl+N] [Ctrl+T]
  Close the tab: [Ctrl+W]
  Close several tabs:
  Next or previous tab: [Ctrl+Tab] [Ctrl+Shift+Tab]
  Change the order: [drag]
  Close Notebook: [Ctrl+Q]
  When the app opens again:
  One window:
Saving:
  Save: [Ctrl+S]
  The first time a note is saved:
  Unsaved changes: [●]
  Folder with an unsaved note: [○]
  Closing with unsaved changes:
  File changed by another program:
Google Drive:
  Connect an account:
  What is sent:
  When it is sent and received:
  A note changed on another computer:
  A note changed on both computers:
  Notes renamed, moved or deleted:
  Files put in Drive by other ways:
  Private notes:
  The cloud in the top bar:
  Disconnect:
Find and move around:
  Find in the note: [Ctrl+F]
  Next or previous result: [Enter] [Shift+Enter]
  Close the search: [Esc]
  Half a screen down or up: [Ctrl+D] [Ctrl+U]
Zoom and width:
  Closer or farther: [Ctrl++] [Ctrl+=] [Ctrl+-]
  With the mouse: [Ctrl+wheel]
  Back to 100%: [Ctrl+0]
  See the whole note:
  Full width: [Alt+W]
Helix keys:
  Go back to NORMAL: [Esc]
  Write before or after the caret: [i] [a]
  Write in a new line below: [o]
  Go left, down, up or right: [h] [j] [k] [l]
  Go to the next word or to the one before: [w] [b]
  Go to the start or to the last line of the note: [gg] [ge]
  Go to the start, the end or the first text of the line: [gh] [gl] [gs]
  Next or previous tab: [gn] [gp]
  Select while moving: [v]
  Select the word: [miw] [maw]
  Select the line: [x]
  Select inside a pair: [mi(] [mi"]
  Delete the selection: [d]
  Check or uncheck the task: [Enter]
  Copy the selection: [y]
  Paste after the selection: [p]
  Undo or redo: [u] [U]
  Find in the note: [/]
Settings and files:
  Settings: [Ctrl+,]
  This help: [F1]
  Changing the notes folder:
  Exporting:
  Importing:
  Markdown that the app does not format:
  Where the settings are: [~/.config/notebook/config.toml]
`;

/** The subjects in English, and the keys of the texts they took. */
function english(hasSync = true) {
  const used = new Set();
  const subjects = subjectsIn(
    (key) => {
      used.add(key);
      return languages[0][key];
    },
    shortcuts,
    hasSync,
  );
  return { subjects, used };
}

test("every text of the help is there, and none is left over", () => {
  const used = new Set([...english().used, ...english(false).used]);
  const parts = /^help\.(title|close|search|subjects|results?|none)$/;
  for (const texts of languages) {
    const there = Object.keys(texts).filter((key) => key.startsWith("help.") && !parts.test(key));
    assert.deepEqual([...used].sort(), there.sort());
  }
});

test("every shortcut is in the help", () => {
  const told = SUBJECTS.flatMap(({ entries }) => entries.flatMap(({ ways }) => ways))
    .map(({ action }) => action)
    .filter(Boolean);
  assert.deepEqual([...new Set(told)].sort(), shortcuts.map(({ id }) => id).sort());
});

test("each way has its look", () => {
  const { subjects } = english();
  assert.equal(subjects.length, 11);
  const [writing, blocks, , , , saving] = subjects;
  assert.deepEqual([writing.id, writing.name], ["writing", "Writing"]);
  assert.match(writing.intro, /always shown formatted/);
  assert.deepEqual(
    writing.entries.find(({ label }) => label === "Bold"),
    {
      label: "Bold",
      detail: "",
      ways: [
        { kind: "type", text: "**text**" },
        { kind: "key", text: "Ctrl+B" },
      ],
    },
  );
  assert.deepEqual(writing.entries.find(({ label }) => label === "Undo or redo").ways, [
    { kind: "key", text: "Ctrl+Z" },
    { kind: "key", text: "Ctrl+Shift+Z" },
    { kind: "key", text: "Ctrl+Y" },
  ]);
  assert.deepEqual(writing.entries[0], {
    label: "Heading",
    detail: "From # to ######, largest to smallest, with a space after",
    ways: [{ kind: "type", text: "# " }],
  });
  assert.deepEqual(blocks.entries.at(-2).ways, [
    { kind: "words", text: "right click" },
    { kind: "key", text: "Shift+F10" },
  ]);
  assert.deepEqual(saving.entries[1].ways, []);
});

test("a Notebook with no sync does not tell of it", () => {
  const { subjects, used } = english(false);
  assert.equal(subjects.length, 10);
  assert.ok(![...used].some((key) => key.includes("sync")));
  assert.doesNotMatch(subjects.at(-1).intro, /Drive/);
  assert.match(english().subjects.at(-1).intro, /Drive/);
});

test("the help, as a whole", () => {
  const { subjects } = english();
  const lines = subjects.flatMap(({ name, entries }) => [
    `${name}:`,
    ...entries.map(
      ({ label, ways }) => `  ${label}:${ways.map(({ text }) => ` [${text}]`).join("")}`,
    ),
  ]);
  assert.deepEqual(lines, WHOLE.trim().split("\n"));
});

const way = (text) => ({ kind: "key", text });
const some = [
  {
    id: "a",
    name: "A",
    intro: "",
    entries: [
      { label: "Abrir ação", detail: "", ways: [way("Ctrl+B"), way("F2")] },
      { label: "Outra", detail: "Uma ação maior", ways: [] },
    ],
  },
  { id: "b", name: "B", intro: "", entries: [{ label: "Nada", detail: "", ways: [way("F2")] }] },
];

test("the search marks what matched, and keeps every subject", () => {
  const [a, b] = searchHelp(some, "ACAO");
  assert.deepEqual([a.id, a.name, b.id], ["a", "A", "b"]);
  assert.deepEqual(
    a.entries.map(({ labelMatch, detailMatch }) => [labelMatch, detailMatch]),
    [
      [{ from: 6, to: 10 }, null],
      [null, { from: 4, to: 8 }],
    ],
  );
  assert.deepEqual(a.entries[0].ways, [
    { kind: "key", text: "Ctrl+B", found: false },
    { kind: "key", text: "F2", found: false },
  ]);
  assert.deepEqual(b.entries, []);
});

test("spaces do not count", () => {
  const [a] = searchHelp(some, " abrir  a ");
  assert.deepEqual(a.entries[0].labelMatch, { from: 0, to: 7 });
  assert.deepEqual(searchHelp(some, "raca")[0].entries[0].labelMatch, { from: 4, to: 9 });
});

test("keys are searched too", () => {
  const [a, b] = searchHelp(some, "f2");
  assert.deepEqual(
    a.entries.map(({ label }) => label),
    ["Abrir ação"],
  );
  assert.deepEqual(
    a.entries[0].ways.map(({ found }) => found),
    [false, true],
  );
  assert.equal(b.entries.length, 1);
});

test("nothing typed is no search", () => {
  assert.equal(searchHelp(some, ""), null);
  assert.equal(searchHelp(some, "  "), null);
});
