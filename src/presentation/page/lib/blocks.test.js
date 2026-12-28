import assert from "node:assert/strict";
import { test } from "node:test";

import { BLOCKS, CLOSE, insertBlock, offered, slash } from "./blocks.js";
import { after, note, shown } from "./support.test.js";
import { tableRules } from "./table.js";

const NAMES = {
  heading: ["Heading", "Título"],
  list: ["List", "Lista"],
  numbered: ["Numbered list", "Lista numerada"],
  tasks: ["Task list", "Lista de tarefas"],
  table: ["Table", "Tabela"],
  quote: ["Quote", "Citação"],
  divider: ["Divider", "Divisor"],
  code: ["Code block", "Bloco de código"],
  link: ["Link", "Link"],
  image: ["Image", "Imagem"],
};

const type = (state, text, userEvent = "input.type") => {
  const { head } = state.selection.main;
  return state.update({
    changes: { from: head, insert: text },
    selection: { anchor: head + text.length },
    userEvent,
  }).state;
};
const typed = (before, text) =>
  [...text].reduce((state, char) => type(state, char), note(before, [slash, tableRules]));
const names = (state) => offered(state, NAMES).map(({ name }) => name);
const all = BLOCKS.map(({ name }) => name);

test("each block says what to type for the same", () => {
  assert.deepEqual(
    BLOCKS.map(({ keys }) => keys),
    ["#", "-", "1.", "[ ]", "/table", ">", "---", "```", "[ ]( )", "![ ]( )"],
  );
});

test("typing / in an empty line opens the menu", () => {
  assert.deepEqual(names(typed("|", "/")), all);
  assert.deepEqual(names(typed("um\n|\ndois", "/")), all);
  assert.equal(typed("um\n|", "/").field(slash), 3);
  for (const before of ["um |", "> |", "- |", "```\n|\n```", "|x", "- a\n|"]) {
    assert.deepEqual(names(typed(before, "/")), [], before);
  }
  assert.deepEqual(names(note("/|", [slash])), []);
  assert.deepEqual(names(type(note("|", [slash]), "/", "input.paste")), []);
  assert.deepEqual(names(note("|", [slash])), []);
});

test("what is typed next narrows it, in both languages", () => {
  const cases = {
    "/ta": ["tasks", "table"],
    "/tabela": ["table"],
    "/TABLE": ["table"],
    "/titulo": ["heading"],
    "/lista": ["list", "numbered", "tasks"],
    "/lista n": ["numbered"],
    "/tarefas": ["tasks"],
    "/codigo": ["code"],
    "/imagem": ["image"],
    "/abela": [],
    "/zzz": [],
  };
  for (const [text, wanted] of Object.entries(cases)) {
    assert.deepEqual(names(typed("|", text)), wanted, text);
  }
});

test("a name that finds nothing leaves the menu waiting", () => {
  const state = typed("|", "/tz");
  const back = state.update({ changes: { from: 2, to: 3 }, userEvent: "delete" }).state;
  assert.deepEqual(names(back), ["heading", "tasks", "table"]);
});

test("closes with the caret elsewhere, a space, the / gone or Esc", () => {
  const state = typed("um\n|", "/ta");
  const closed = (spec) => names(state.update(spec).state);
  assert.deepEqual(closed({ selection: { anchor: 0 } }), []);
  assert.deepEqual(closed({ selection: { anchor: 4 } }), []);
  assert.deepEqual(closed({ selection: { anchor: 3, head: 6 } }), []);
  assert.deepEqual(closed({ userEvent: CLOSE }), []);
  assert.deepEqual(closed({ changes: { from: 3, to: 6 } }), []);
  assert.deepEqual(closed({ changes: { from: 3, to: 4 } }), []);
  assert.deepEqual(names(typed("|", "/ ta")), []);
  assert.deepEqual(names(typed("|", "/\n/ta")), ["tasks", "table"]);
  assert.deepEqual(closed({ selection: { anchor: 2 } }), []);
  const after = state.update({ userEvent: CLOSE }).state;
  assert.deepEqual(names(type(after, "b")), []);
  const first = typed("|", "/ta").update({ userEvent: CLOSE }).state;
  assert.deepEqual(names(type(first, "b")), []);
  const again = state.update({ changes: { from: 4, to: 6 }, userEvent: "delete" }).state;
  assert.deepEqual(names(again), all);
  assert.deepEqual(closed({ changes: { from: 3, insert: "x\n" } }), ["tasks", "table"]);
  // It follows the line when the text above it changes.
  assert.deepEqual(closed({ changes: { from: 0, insert: "xx" } }), ["tasks", "table"]);
});

test("the menu does not follow the caret to another line with a /", () => {
  const state = typed("/l\n|", "/");
  assert.deepEqual(names(state.update({ selection: { anchor: 2 } }).state), []);
});

test("puts each block in place of what was typed", () => {
  const cases = {
    heading: ["um\n/tab|\ndois", "um\n# |\ndois"],
    list: ["/|", "- |"],
    numbered: ["/|", "1. |"],
    tasks: ["/|", "- [ ] |"],
    quote: ["/|", "> |"],
    link: ["/|", "[|]()"],
    image: ["a\n/im|\nb", "a\n|/im|\nb"],
    divider: ["/|", "---\n|"],
    code: ["um\n/|\ndois", "um\n```\n|\n```\ndois"],
  };
  for (const [name, [before, wanted]] of Object.entries(cases)) {
    assert.equal(
      after(before, (state) => insertBlock(state, name)),
      wanted,
      name,
    );
  }
  assert.equal(
    after("um\n/|\ndois", (state) => insertBlock(state, "divider")),
    "um\n\n---\n|\ndois",
  );
  assert.equal(
    after("\n/|", (state) => insertBlock(state, "divider")),
    "\n---\n|",
  );
});

test("a table goes between empty lines, with the caret in its first cell", () => {
  const insert = (text) => {
    const [before, rest] = text.split("¦");
    const state = note(`${before}/|${rest}`, [slash, tableRules]);
    const next = state.update(insertBlock(state, "table")).state;
    const { head } = next.selection.main;
    return [next.sliceDoc(0, head), next.sliceDoc(head)];
  };
  const rest = "  |  |\n| --- | --- |\n|  |  |".slice(1);
  assert.deepEqual(insert("¦"), ["| ", `${rest}\n`]);
  assert.deepEqual(insert("um\n¦"), ["um\n\n| ", `${rest}\n`]);
  assert.deepEqual(insert("um\n\n¦\n"), ["um\n\n| ", `${rest}\n`]);
  assert.deepEqual(insert("¦\ndois"), ["| ", `${rest}\n\ndois`]);
  assert.deepEqual(insert("¦\n\ndois"), ["| ", `${rest}\n\ndois`]);
  assert.deepEqual(insert(" \n¦\n  \nx"), [" \n| ", `${rest}\n  \nx`]);
});

test("a block goes in as an edit of its own kind", () => {
  const spec = insertBlock(note("/|"), "table");
  assert.equal(spec.userEvent, "input.table");
  assert.equal(shown(note("/|").update(spec).state).includes("| --- |"), true);
});
