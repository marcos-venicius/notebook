import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import { DEEPEST, lookOf, piecesOf } from "./look.js";
import { normal } from "./mode.js";
import { cellLanguage } from "./note.js";
import { note } from "./support.test.js";

/** The look of a note, each part as one line of text. */
function looks(text, ranges) {
  const state = note(text);
  return lookOf(state, ranges ?? [{ from: 0, to: state.doc.length }]).map(
    ({ kind, from, to, name, on }) =>
      [kind, kind === "line" ? from : `${from}-${to}`, name, on]
        .filter((v) => v !== undefined)
        .join(" "),
  );
}

/** With the caret far from everything. */
const away = (text) => looks(`${text}\n\n|`);

test("plain text has no look", () => {
  assert.deepEqual(away("text"), []);
});

test("a heading's marks show in the margin with the caret in it", () => {
  assert.deepEqual(away("# T"), ["line 0 heading heading-1", "hide 0-2"]);
  assert.deepEqual(looks("### T|"), ["line 0 heading heading-3", "style 0-4 mark margin"]);
  assert.deepEqual(looks("#|"), ["line 0 heading heading-1", "style 0-1 mark margin"]);
  assert.deepEqual(away("## T ##"), ["line 0 heading heading-2", "hide 0-3", "hide 4-7"]);
  assert.deepEqual(looks("|## T ##"), [
    "line 0 heading heading-2",
    "style 0-3 mark margin",
    "style 4-7 mark",
  ]);
  assert.deepEqual(away("## T  ##").slice(1), ["hide 0-3", "hide 4-8"]);
  assert.deepEqual(away("# #"), ["line 0 heading heading-1", "hide 0-2", "hide 2-3"]);
});

test("a note only to be read shows no marks", () => {
  const state = note("|# **a**", EditorState.readOnly.of(true));
  const kinds = lookOf(state, [{ from: 0, to: state.doc.length }]).map(({ name }) => name);
  assert.ok(!kinds.includes("mark") && !kinds.includes("mark margin"));
});

test("a heading underlined with = or -", () => {
  assert.deepEqual(away("a\nb\n==="), [
    "line 0 heading heading-1",
    "line 2 heading heading-1",
    "hide 4-7",
  ]);
  assert.deepEqual(looks("T|\n---"), ["line 0 heading heading-2", "style 2-5 mark"]);
  assert.deepEqual(looks("T\n-|"), ["style 2-3 mark"], "it may be a list being typed");
});

test("bold and italic hide their marks away from the caret", () => {
  assert.deepEqual(away("**a** _b_"), [
    "style 0-5 strong",
    "hide 0-2",
    "hide 3-5",
    "style 6-9 emphasis",
    "hide 6-7",
    "hide 8-9",
  ]);
  assert.deepEqual(looks("**a**| _b_"), [
    "style 0-5 strong",
    "style 0-2 mark",
    "style 3-5 mark",
    "style 6-9 emphasis",
    "hide 6-7",
    "hide 8-9",
  ]);
  assert.deepEqual(looks("**a** |_b_").slice(0, 3), ["style 0-5 strong", "hide 0-2", "hide 3-5"]);
  assert.deepEqual(looks("|x **a**| b")[1], "style 2-4 mark", "a selection counts too");
});

test("unclosed marks are text", () => {
  assert.deepEqual(away("**a *b <u>c [d](e"), []);
});

test("underline", () => {
  assert.deepEqual(away("a <u>b</u>"), ["style 5-6 underline", "hide 2-5", "hide 6-10"]);
  assert.deepEqual(looks("a |<u>b</u>"), [
    "style 5-6 underline",
    "style 2-5 mark",
    "style 6-10 mark",
  ]);
  assert.deepEqual(looks("a <u>b</u>|")[1], "style 2-5 mark");
  assert.deepEqual(away("<u></u>"), ["hide 0-3", "hide 3-7"]);
  assert.deepEqual(away("<u>a <u>b</u> c</u>"), [
    "style 3-15 underline",
    "hide 0-3",
    "hide 15-19",
    "style 8-9 underline",
    "hide 5-8",
    "hide 9-13",
  ]);
  assert.deepEqual(away("<b>a</b> </u> <u>"), []);
  assert.deepEqual(away("<u>a<b>"), []);
  const second = looks("<u>a\nb</u>\n\n|", [{ from: 5, to: 10 }]);
  assert.deepEqual(second, ["style 3-6 underline", "hide 0-3", "hide 6-10"]);
});

test("a link shows its text, and its address with the caret in it", () => {
  assert.deepEqual(away("[a](b 'c')"), ["style 1-2 link", "hide 0-1", "hide 2-10"]);
  assert.deepEqual(looks("[a|](b)"), ["style 1-2 link", "style 0-1 mark", "style 2-6 mark"]);
  assert.deepEqual(away("[a] [b][c]"), []);
});

test("an escaped character hides its backslash", () => {
  assert.deepEqual(away("a \\*b"), ["hide 2-3"]);
  assert.deepEqual(looks("a \\*|b"), ["style 2-3 mark"]);
});

test("quotes", () => {
  assert.deepEqual(away("> a\n>b"), [
    "line 0 quote",
    "line 4 quote",
    "line 0 quote-start",
    "hide 0-2",
    "hide 4-5",
  ]);
  assert.deepEqual(looks("> a|\n> b").slice(-2), ["style 0-2 mark", "hide 4-6"]);
  assert.equal(away("> > a").filter((look) => look.endsWith("quote-start")).length, 1);
});

test("bullets and numbers", () => {
  assert.deepEqual(away("- a\n  1. b"), [
    "line 0 item depth-0",
    "bullet 0-2",
    "line 4 item depth-1",
    "hide 4-6",
    "style 6-9 number",
  ]);
  assert.deepEqual(looks("- a|"), ["line 0 item depth-0", "bullet 0-2"], "with the caret too");
  assert.deepEqual(looks("1.|"), ["line 0 item depth-0", "style 0-2 number"]);
});

test("tasks", () => {
  assert.deepEqual(away("- [ ] a"), ["line 0 item depth-0", "check 0-6 false"]);
  assert.deepEqual(away("- [X] a"), ["line 0 item depth-0", "check 0-6 true", "style 6-7 done"]);
  assert.deepEqual(away("1. [x] a"), [
    "line 0 item depth-0",
    "style 0-3 number",
    "check 3-7 true",
    "style 7-8 done",
  ]);
});

test("the other lines of an item hang with it", () => {
  assert.deepEqual(away("- a\n  b\nc\n\n  d"), [
    "line 0 item depth-0",
    "bullet 0-2",
    "line 4 item depth-0",
    "hide 4-6",
    "line 8 item depth-0",
    "line 11 item depth-0",
    "hide 11-13",
  ]);
  assert.deepEqual(away("> - a\n>   b").slice(-3), [
    "line 6 item depth-0",
    "hide 8-10",
    "hide 6-8",
  ]);
});

test("the other lines of an item in a quote", () => {
  assert.ok(away(">- a\n>\tb").includes("hide 6-7"));
});

test("items stop moving in at some depth", () => {
  const deep = Array.from({ length: DEEPEST + 3 }, (_, n) => `${"  ".repeat(n)}- a`).join("\n");
  const names = away(`${deep}\n${"  ".repeat(DEEPEST + 3)}b`).filter((look) =>
    look.startsWith("line"),
  );
  assert.equal(names.length, DEEPEST + 4);
  assert.match(names[DEEPEST], new RegExp(`depth-${DEEPEST}$`));
  assert.match(names[DEEPEST + 2], new RegExp(`depth-${DEEPEST}$`));
  assert.match(names[DEEPEST + 3], new RegExp(`depth-${DEEPEST}$`));
});

test("a divider", () => {
  assert.deepEqual(away("***"), ["rule 0-3"]);
  assert.deepEqual(looks("***|"), ["style 0-3 mark"]);
});

test("what Notebook does not format shows as it is", () => {
  for (const text of ["![**a**](b)", "<div>\n**a**\n</div>", "|**a**|b|\n|-|-|"]) {
    assert.deepEqual(looksPlain(text), [], text);
  }
});

function looksPlain(text) {
  const state = note(`${text.replaceAll("|", "¦")}|`);
  const doc = state.update({ changes: { from: 0, to: text.length, insert: text } }).state;
  return lookOf(doc, [{ from: 0, to: doc.doc.length }]);
}

test("only what is on screen is looked at", () => {
  assert.deepEqual(looks("**a**\n\n**b**\n\n|", [{ from: 7, to: 12 }]), [
    "style 7-12 strong",
    "hide 7-9",
    "hide 10-12",
  ]);
  const quote = looks("> a\n> b\n> c\n\n|", [{ from: 4, to: 7 }]);
  assert.deepEqual(
    quote.filter((look) => /^line \d+ quote$/.test(look)),
    ["line 4 quote"],
  );
  assert.equal(
    looks("**a**\n\n*b*|", [
      { from: 0, to: 5 },
      { from: 7, to: 10 },
    ]).length,
    6,
  );
});

test("a cell's text comes in pieces that look the same", () => {
  const pieces = (doc) => {
    const extensions = [cellLanguage, EditorState.readOnly.of(true)];
    return piecesOf(EditorState.create({ doc, extensions })).map(
      ({ from, to, names }) => `${from} ${doc.slice(from, to)} ${names.join("+")}`,
    );
  };
  assert.deepEqual(pieces(""), []);
  assert.deepEqual(pieces("a"), ["0 a "]);
  assert.deepEqual(pieces("a **b *c* d**"), [
    "0 a  ",
    "4 b  strong",
    "7 c strong+emphasis",
    "9  d strong",
  ]);
  assert.deepEqual(pieces("<u>*a*</u>[b](c)"), ["4 a emphasis+underline", "11 b link"]);
  const quote = note("> *a* b\n|", [EditorState.readOnly.of(true)]);
  assert.deepEqual(piecesOf(quote), [
    { from: 3, to: 4, names: ["emphasis"] },
    { from: 5, to: 8, names: [] },
  ]);
});

test("what a search found is a style like the others", () => {
  const cell = note("a **bc** d|", [EditorState.readOnly.of(true)]);
  assert.deepEqual(piecesOf(cell, [{ from: 0, to: 5, name: "found" }]), [
    { from: 0, to: 2, names: ["found"] },
    { from: 4, to: 5, names: ["strong", "found"] },
    { from: 5, to: 6, names: ["strong"] },
    { from: 8, to: 10, names: [] },
  ]);
});

test("inline code, whose marks show with the caret in it", () => {
  assert.deepEqual(away("a `**b**`"), ["style 3-8 code", "hide 2-3", "hide 8-9"]);
  assert.deepEqual(looks("a `b|`"), ["style 3-4 code", "style 2-3 mark", "style 4-5 mark"]);
  assert.deepEqual(away("`` `a ``"), ["style 3-5 code", "hide 0-3", "hide 5-8"]);
  assert.deepEqual(looks("|``` a```").length, 3);
});

test("a block of code, with its fences only where the caret is", () => {
  const box = ["line 0 block", "line 6 block", "line 12 block"];
  const ends = ["line 0 block-start", "line 12 block-end"];
  assert.deepEqual(away("```xx\n**a**\n```"), [...box, ...ends, "language 0-5 xx", "hide 12-15"]);
  assert.deepEqual(looks("```xx\n**|a**\n```"), [
    ...box,
    ...ends,
    "style 0-5 mark",
    "style 12-15 mark",
  ]);
  const closing = (text) => looks(text).filter((look) => look.startsWith("style"));
  assert.equal(closing("```xx\na\n```|").length, 2);
  assert.equal(closing("|```xx\na\n```").length, 2);
  assert.deepEqual(away("```\n```").slice(-2), ["language 0-3 ", "hide 4-7"]);
  assert.deepEqual(
    away("  a\n  ```\n  b\n  ```").filter((look) => look.startsWith("hide")),
    ["hide 16-19", "hide 10-12", "hide 14-16"],
    "the indentation goes only from the lines under the opening",
  );
  assert.deepEqual(looks("|a\n\n```xx y").slice(-1), ["language 3-10 xx"], "nothing closes it");
});

test("a block between no fences", () => {
  assert.deepEqual(away("    **a**\n    b"), [
    "line 0 block",
    "line 10 block",
    "line 0 block-start",
    "line 10 block-end",
  ]);
});

test("a block in an item or a quote", () => {
  assert.deepEqual(away("- ```\n    a\n\n  ```"), [
    "line 0 item depth-0",
    "bullet 0-2",
    "line 0 block item depth-0",
    "line 6 block item depth-0",
    "line 12 block item depth-0",
    "line 13 block item depth-0",
    "line 0 block-start",
    "line 13 block-end",
    "language 2-5 ",
    "hide 15-18",
    "hide 6-8",
    "hide 13-15",
  ]);
  const deep = `${Array.from({ length: 11 }, (_, n) => `${"  ".repeat(n)}- `).join("a\n")}\`\`\``;
  assert.ok(away(deep).some((look) => look.endsWith(`block item depth-${DEEPEST}`)));
  const quote = away("> ```\n>  a\n> ```");
  assert.ok(!quote.some((look) => look === "hide 8-9"), "a space of the code stays");
  assert.ok(quote.includes("hide 6-8"), "but not the marks of the quote");
});

test("code has the colors of its language", () => {
  const colors = (text, ranges) => looks(text, ranges).filter((look) => look.includes("code-"));
  assert.deepEqual(colors('```js\nlet a = "b"; // c\n```\n\n|'), [
    "style 6-9 code-keyword",
    "style 14-17 code-string",
    "style 19-23 code-comment",
  ]);
  assert.deepEqual(colors("> ```JS x\n> let a\n> /* b\n> c */\n> ```\n\n|"), [
    "style 12-15 code-keyword",
    "style 20-25 code-comment",
    "style 27-31 code-comment",
  ]);
  assert.deepEqual(colors("```xx\nlet a\n```\n\n|"), []);
  assert.deepEqual(colors("```\nlet a\n```\n\n|"), []);
});

test("only the code on screen is looked at", () => {
  const text = "- ```js\n  let a\n  let b\n  let c\n  ```\n\n|";
  const seen = looks(text, [{ from: 16, to: 23 }]);
  assert.deepEqual(
    seen.filter((look) => /code-|^hide/.test(look)),
    ["hide 34-37", "hide 16-18", "style 18-21 code-keyword"],
  );
  assert.deepEqual(
    seen.filter((look) => /line \d+ block item/.test(look)),
    ["line 16 block item depth-0"],
  );
  const long = "```js\n/* a\nb\nc */\n```\n\n|";
  assert.deepEqual(
    looks(long, [{ from: 11, to: 12 }]).filter((look) => look.includes("code-")),
    ["style 11-12 code-comment"],
  );
});

test("in NORMAL no mark shows for the caret", () => {
  const state = note(
    "|# **a**",
    normal.init(() => true),
  );
  assert.deepEqual(
    lookOf(state, [{ from: 0, to: state.doc.length }]).filter(({ name }) => /mark/.test(name)),
    [],
  );
});
