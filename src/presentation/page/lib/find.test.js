import assert from "node:assert/strict";
import { test } from "node:test";
import {
  countOf,
  currentMatch,
  finding,
  matchFrom,
  nextMatch,
  search,
  selectedText,
} from "./find.js";
import { note } from "./support.test.js";
import { tables } from "./table.js";

const extensions = [tables, finding];

/** `text`, with its caret or selection at `¦`, being searched for `query`. */
function searched(text, query) {
  const state = note(text.replaceAll("|", "\u0001").replaceAll("¦", "|"), extensions);
  const back = state.sliceDoc().replaceAll("\u0001", "|");
  return state
    .update({ changes: { from: 0, to: state.doc.length, insert: back }, filter: false })
    .state.update({ selection: state.selection, effects: search.of(query) }).state;
}

const texts = (state) =>
  state.field(finding).matches.map(({ from, to }) => state.sliceDoc(from, to));
const t = (key, values) => (values ? `${key} ${Object.values(values).join("/")}` : key);

test("every match is found, whatever its case and accents", () => {
  const state = searched("¦Ação, acao\nAÇÃO e ac\u0327a\u0303o. aca", "acão");
  assert.deepEqual(texts(state), ["Ação", "acao", "AÇÃO", "ac\u0327a\u0303o"]);
  assert.deepEqual(state.field(finding).matches[1], { from: 6, to: 10 });
});

test("matches do not lap over each other", () => {
  assert.deepEqual(searched("¦aaaaa", "aa").field(finding).matches, [
    { from: 0, to: 2 },
    { from: 2, to: 4 },
  ]);
});

test("spaces are looked for as they are", () => {
  assert.equal(texts(searched("¦a b ab", "a b")).length, 1);
  assert.equal(texts(searched("¦a b ab", " ")).length, 2);
});

test("nothing is looked for with nothing typed", () => {
  assert.deepEqual(texts(searched("¦abc", "")), []);
  assert.deepEqual(note("abc|", extensions).field(finding), { query: "", matches: [] });
});

test("in a table, a match is in one cell", () => {
  const table = "| ab | a |\n|---|---|\n| b | --- |";
  const state = searched(`¦ab\n\n${table}\n\nab ---`, "ab");
  assert.deepEqual(state.field(finding).matches, [
    { from: 0, to: 2 },
    { from: 6, to: 8 },
    { from: 38, to: 40 },
  ]);
  assert.deepEqual(texts(searched(`¦${table}`, "a |")), []);
  assert.equal(texts(searched(`¦${table}\n\n---`, "---")).length, 2, "not the line of dashes");
});

test("a table still being typed is text", () => {
  const typed = note("|", extensions).update({
    changes: { from: 0, insert: "a | b\n--|--" },
    selection: { anchor: 11 },
    userEvent: "input",
  }).state;
  const found = typed.update({ effects: search.of("a | b") }).state;
  assert.deepEqual(texts(found), ["a | b"]);
  const left = found.update({ changes: { from: 11, insert: "\n\nx" }, selection: { anchor: 14 } });
  assert.deepEqual(texts(left.state), []);
});

test("the matches follow the note, and only then are they looked for again", () => {
  const state = searched("¦a b", "a");
  const more = state.update({ changes: { from: 3, insert: "a" } }).state;
  assert.equal(texts(more).length, 2);
  const moved = more.update({ selection: { anchor: 1 } }).state;
  assert.equal(moved.field(finding), more.field(finding));
  const again = more.update({ effects: [search.of("x"), search.of("b")] }).state;
  assert.deepEqual(texts(again), ["b"]);
});

test("the current match is the one selected", () => {
  assert.equal(currentMatch(searched("a ¦a¦ a", "a")), 1);
  assert.equal(currentMatch(searched("a ¦a a", "a")), -1);
  assert.equal(currentMatch(searched("a ¦a ¦a", "a")), -1);
  assert.equal(currentMatch(searched("a¦ a¦", "a")), -1);
});

test("it goes to the next match and to the one before, going round", () => {
  const next = (text) => nextMatch(searched(text, "a"), true)?.from;
  const before = (text) => nextMatch(searched(text, "a"), false)?.from;
  assert.equal(next("¦a¦ a a"), 2);
  assert.equal(next("a ¦a a"), 2);
  assert.equal(next("a a ¦a¦"), 0);
  assert.equal(before("a ¦a¦ a"), 0);
  assert.equal(before("a a ¦a"), 2);
  assert.equal(before("a a¦ a"), 2);
  assert.equal(before("¦a¦ a a"), 4);
  assert.equal(next("¦b"), undefined);
  assert.equal(before("¦b"), undefined);
  assert.equal(matchFrom(searched("¦a a", "a"), 0).from, 0);
  assert.equal(matchFrom(searched("¦a a", "a"), 1).from, 2);
  assert.equal(matchFrom(searched("¦a a", "a"), 3).from, 0);
});

test("the text selected is what is looked for first", () => {
  assert.equal(selectedText(note("a |b c| d")), "b c");
  assert.equal(selectedText(note("a |b\nc| d")), "");
  assert.equal(selectedText(note("a| b")), "");
});

test("the count says which match is current", () => {
  assert.equal(countOf(t, searched("a ¦a¦ a", "a")), "find.at 2/3");
  assert.equal(countOf(t, searched("¦a¦ a", "a")), "find.at 1/2");
  assert.equal(countOf(t, searched("a ¦a a", "a")), "find.count 3");
  assert.equal(countOf(t, searched("a¦", "a")), "find.one");
  assert.equal(countOf(t, searched("a¦", "b")), "find.none");
  assert.equal(countOf(t, searched("a¦", "")), "");
});

test("a table that is no longer a draft is searched by its cells", () => {
  const start = searched("| a | b |\n|---|¦\n\nend", "a | b");
  const { head } = start.selection.main;
  const typed = start.update({
    changes: { from: head, insert: "-" },
    selection: { anchor: head + 1 },
    userEvent: "input.type",
  }).state;
  assert.deepEqual(texts(typed), ["a | b"]);
  const left = typed.update({ selection: { anchor: typed.doc.length } }).state;
  assert.deepEqual(texts(left), []);
});
