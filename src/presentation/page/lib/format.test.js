import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import { linkAt, toggle, toggleLink, typed } from "./format.js";
import { after, note } from "./support.test.js";

function check(change, cases) {
  for (const [text, wanted] of cases) {
    assert.equal(after(text, change), wanted, JSON.stringify(text));
  }
}
const bold = (state) => toggle(state, "bold");
const italic = (state) => toggle(state, "italic");
const underline = (state) => toggle(state, "underline");

test("a format goes around the selection, without its outer spaces", () => {
  check(bold, [
    ["a |b| c", "a **|b|** c"],
    ["a|b|c", "a**|b|**c"],
    ["|  a b  |", "  **|a b|**  "],
    ["|é 👩‍👩‍👧|", "**|é 👩‍👩‍👧|**"],
    ["|   |", null],
  ]);
  check(italic, [
    ["a |b| c", "a *|b|* c"],
    ["|a **b**|", "*|a **b**|*"],
    ["|**a** b|", "*|**a** b|*"],
  ]);
  check(underline, [
    ["a |b| c", "a <u>|b|</u> c"],
    ["a |b| <u>c</u>", "a <u>|b|</u> <u>c</u>"],
    ["<u>a</u> |b|", "<u>a</u> <u>|b|</u>"],
  ]);
});

test("and comes off when all of the selection has it", () => {
  check(bold, [
    ["a **|b|** c", "a |b| c"],
    ["a |**b**| c", "a |b| c"],
    ["a |__b__| c", "a |b| c"],
    ["**|a| b**", "|a| **b**"],
    ["**a |b|**", "**a** |b|"],
    ["**a |b| c**", "**a** |b| **c**"],
    ["***|a|***", "*|a|*"],
  ]);
  check(italic, [
    ["*|a|*", "|a|"],
    ["***|a|***", "**|a|**"],
    ["*a **|b|** c*", "*a* **|b|** *c*"],
    ["*a **b |c|** d*", "*a* ***b* |c|** *d*"],
    ["*a **|b| c** d*", "*a* **|b| *c*** *d*"],
    ["*a |**b**| c*", "*a* |**b**| *c*"],
  ]);
  check(underline, [
    ["<u>|a|</u> b", "|a| b"],
    ["<u>a |b| c</u>", "<u>a</u> |b| <u>c</u>"],
  ]);
});

test("a selection that has it in part gets it whole", () => {
  check(bold, [
    ["|a **b** c|", "**|a b c|**"],
    ["**a |b** c|", "**a |b c|**"],
    ["|a **b| c**", "**|a b| c**"],
    ["**a**|b|", "**a|b|**"],
    ["**a** |b| **c**", "**a** **|b|** **c**"],
  ]);
  check(underline, [
    ["|a|<u>b</u>", "<u>|a|b</u>"],
    ["<u>a</u>|b|", "<u>a|b|</u>"],
  ]);
});

test("each line gets its own marks, after the line's", () => {
  check(bold, [
    ["|a\nb|", "**|a**\n**b|**"],
    ["|a\n\nb|", "**|a**\n\n**b|**"],
    ["|- a\n- [x] b\n1. c\n> d\n### e|", "- **|a**\n- [x] **b**\n1. **c**\n> **d**\n### **e|**"],
    ["|**a**\n**b**|", "|a\nb|"],
    ["|**a**\nb|", "**|a**\n**b|**"],
    ["|10. a|", "10. **|a|**"],
    ["|a\n|b", "**|a|**\nb"],
    ["|-a\n#b\n1.c|", "**|-a**\n**#b**\n**1.c|**"],
  ]);
});

test("the marks of two formats never cross", () => {
  check(italic, [
    ["**a |b** c|", "**a *|b*** *c|*"],
    ["|a **b| c**", "*|a* ***b|* c**"],
    ["<u>a |b</u> c|", "<u>a *|b*</u> *c|*"],
    ["[a |b](x) c|", "[a *|b*](x) *c|*"],
    ["a |b **c** d| e", "a *|b **c** d|* e"],
    ["**a |b| c**", "**a *|b|* c**"],
    ["|**a| b**", "***|a|* b**"],
    ["**a |b**|", "**a *|b|***"],
    ["**a|** b|", "**a** *|b|*"],
    ["a |b **|c**", "a *|b|* **c**"],
  ]);
  check(bold, [["*a |b* c|", "*a **|b*** **c|**"]]);
});

test("with no selection, the marks wait for text", () => {
  check(bold, [
    ["|", "**|**"],
    ["**|**", "|"],
    ["a **|** b", "a | b"],
    ["***|***", "*|*"],
    ["*|*", "***|***"],
  ]);
  check(italic, [
    ["|", "*|*"],
    ["*|*", "|"],
    ["**|**", "***|***"],
    ["***|***", "**|**"],
    ["*|", "**|*"],
    ["a\n*|*", "a\n|"],
    ["a\n*|**", "a\n|*"],
  ]);
  check(underline, [
    ["|", "<u>|</u>"],
    ["<u>|</u>", "|"],
    ["<u>|", "<u><u>|</u>"],
    ["|</u>", "<u>|</u></u>"],
    ["*|*", "*<u>|</u>*"],
  ]);
});

test("with no selection inside a format, the format comes off", () => {
  check(bold, [
    ["a **b|c** d", "a b|c d"],
    ["**a *b|c* d**", "a *b|c* d"],
  ]);
  check(italic, [["**a *b|c* d**", "**a b|c d**"]]);
  check(underline, [["<u>a|b</u>", "a|b"]]);
  check(underline, [["<u>a</u> |b", "<u>a</u> <u>|</u>b"]]);
});

test("a link goes around the selection and asks for its address", () => {
  check(toggleLink, [
    ["a |b| c", "a [b](|) c"],
    ["- | a |", "-  [a](|) "],
    ["a|", "a[|]()"],
    ["|  |", null],
  ]);
});

test("and comes off, leaving its text", () => {
  check(toggleLink, [
    ["[a|b](c)", "a|b"],
    ["|[a](b)|", "|a|"],
    ["[a|](b 'c') d", "a| d"],
    ["[a|]", "[a[|]()]"],
  ]);
});

test("the address of a link", () => {
  const cases = [
    ["[a|](https://b.c)", "https://b.c"],
    ["[a|](<b c.md>)", "b c.md"],
    ["[a|](b 'c')", "b"],
    ["[a|]", null],
    ["[a|](b<c)", "b<c"],
    ["[a|](b>c)", "b>c"],
    ["a|", null],
    ["![a|](b)", null],
  ];
  for (const [text, wanted] of cases) {
    const state = note(text);
    assert.equal(linkAt(state, state.selection.main.head), wanted, text);
  }
});

const type = (text) => (state) =>
  typed(state, state.selection.main.from, state.selection.main.to, text);

test("[ ] and a space start a task", () => {
  check(type(" "), [
    ["[ ]|", "- [ ] |"],
    ["[x]|", "- [x] |"],
    ["a\n[X]|", "a\n- [X] |"],
    ["> [ ]|", "> - [ ] |"],
    ["- [ ]|", null],
    ["a [ ]|", null],
    ["[ ] |", null],
    ["[ ]|a", null],
    ["|[ ]|", null],
    ["[ ]|\nb|", null],
    ["[| ]", null],
    [">[ ]|", ">- [ ] |"],
  ]);
  check(type("x"), [["[ ]|", null]]);
});

test("--- under a paragraph is a divider and not a heading", () => {
  check(type("-"), [
    ["a\n--|", "a\n\n---|"],
    ["**a**\n--|", "**a**\n\n---|"],
    ["a\nb\n--|", "a\nb\n\n---|"],
    ["> a\n> --|", "> a\n>\n> ---|"],
    ["--|", null],
    ["a\n\n--|", null],
    ["- a\n--|", null],
    ["# a\n--|", null],
    ["---\n--|", null],
    ["a\n-|", null],
    ["a\n---|", null],
    ["a\n--|b", null],
    ["a\n-|-", null],
    ["a\n  \n--|", null],
    ["\\\n--|", "\\\n\n---|"],
  ]);
  check(type("a"), [["a\n--|", null]]);
});

test("every change can be undone as an edit", () => {
  for (const [text, change] of [
    ["|a|", bold],
    ["|", bold],
    ["**|**", bold],
    ["**a|**", bold],
    ["|a|", toggleLink],
    ["[a|](b)", toggleLink],
    ["[ ]|", type(" ")],
    ["a\n--|", type("-")],
  ]) {
    assert.match(change(note(text)).userEvent, /^input/, text);
  }
});

const code = (state) => toggle(state, "code");

test("inline code goes around the selection, and comes off", () => {
  check(code, [
    ["a |b| c", "a `|b|` c"],
    ["a `|b|` c", "a |b| c"],
    ["a |`b`| c", "a |b| c"],
    ["`a |b| c`", "`a` |b| `c`"],
    ["|a `b` c|", "`|a b c|`"],
    ["|a\n- b|", "`|a`\n- `b|`"],
    ["a|", "a`|`"],
    ["a `|` b", "a | b"],
    ["`|", "``|`"],
    ["|`", "`|``"],
    ["a `|``", "a ``|```"],
    ["a `b|`", "a b|"],
    ["`` |a`b| ``", "|a`b|"],
  ]);
});

test("code with backticks in it has more of them around", () => {
  check(code, [
    ["|a`b|", "``|a`b|``"],
    ["|`a|", "`` |`a| ``"],
    ["|a`|", "`` |a`| ``"],
    ["|a``b`c|", "```|a``b`c|```"],
  ]);
});

test("a format is not put inside code, nor left there", () => {
  check(code, [
    ["|a **b** *c* <u>d</u>|", "`|a b c d|`"],
    ["**a |b** c|", "**a `|b`** `c|`"],
    ["**|a|**", "**`|a|`**"],
    ["|[a](b)|", "`|[a](b)|`"],
    ["<u>x</u> |a|", "<u>x</u> `|a|`"],
    ["**a**|b|", "**a**`|b|`"],
    ["|b|**a**", "`|b|`**a**"],
    ["|**a** b|", "`|a b|`"],
  ]);
  check(bold, [
    ["`a |b| c`", "**|`a b c`|**"],
    ["|x `a| b`", "**|x `a b`|**"],
    ["`a` |b|", "`a` **|b|**"],
    ["`a`|b|", "`a`**|b|**"],
    ["|b|`a`", "**|b|**`a`"],
    ["**`|a|`**", "|`a`|"],
    ["`a|b`", null],
    ["**`a|b`**", "`a|b`"],
    ["|`a`", "**|**`a`"],
    ["`a`|", "`a`**|**"],
    ["**a** `|`", "**a** `**|**`"],
  ]);
  check(toggleLink, [
    ["`a|b`", null],
    ["`a |b| c`", "[`a b c`](|)"],
    ["|`a`", "[|]()`a`"],
  ]);
});

test("nothing formats a block of code", () => {
  for (const change of [bold, italic, underline, code, toggleLink]) {
    check(change, [
      ["```\na|b\n```", null],
      ["```\n|ab|\n```", null],
      ["    a|b", null],
      ["```|\n```", null],
    ]);
  }
  check(bold, [["|a\n```\nb\n```\nc|", "**|a**\n```\nb\n```\n**c|**"]]);
});

test("what is typed in a block of code stays as typed", () => {
  const type = (text) => (state) => typed(state, ...ends(state), text);
  const ends = ({ selection: { main } }) => [main.from, main.to];
  check(type(" "), [["```\n[ ]|\n```", null]]);
  check(type("-"), [["    a\n    --|", null]]);
  check(type("`"), [
    ["``|", "```|\n```"],
    ["``|a|", null],
    ["``|\na|", null],
    ["```\na|\n```", null],
    ["```|x\n```", "```|x\n```"],
  ]);
});

test("the rules of the editor see a format as one edit", () => {
  const rule = EditorState.transactionFilter.of((transaction) =>
    transaction.isUserEvent("input")
      ? transaction
      : [transaction, { changes: { from: 0, insert: "x" }, sequential: true }],
  );
  assert.equal(after("**a** |b|", bold, rule), "**a** **|b|**");
});
