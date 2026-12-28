import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import {
  indentItems,
  itemAt,
  leaveList,
  leaveQuote,
  outdentItems,
  partsOf,
  renumber,
  snap,
  toggleTask,
} from "./lists.js";
import { treeOf } from "./note.js";
import { after, note, readingClock, shown } from "./support.test.js";

const renumbering = EditorState.transactionFilter.of((transaction) => {
  const changes = transaction.docChanged ? renumber(transaction) : [];
  return changes.length > 0 ? [transaction, { changes, sequential: true }] : transaction;
});

/** Checks what `change` makes of each text, numbering lists as the editor does. */
function check(change, cases) {
  for (const [text, wanted] of cases) {
    assert.equal(after(text, change, renumbering), wanted, JSON.stringify(text));
  }
}

test("Tab puts an item inside the one before it", () => {
  check(indentItems, [
    ["- a\n- b|", "- a\n  - b|"],
    ["- a\n- [ ] b|", "- a\n  - [ ] b|"],
    ["* a\n* b|", "* a\n  * b|"],
    ["- a\n\n- b|", "- a\n\n  - b|"],
    ["- a\n- |", "- a\n  - |"],
    ["- z\n- a\n- b|", "- z\n- a\n  - b|"],
    ["- a **x**\n- b|", "- a **x**\n  - b|"],
    ["- a\n  - b\n  - c|", "- a\n  - b\n    - c|"],
    ["10. a\n11. b|", "10. a\n    1. b|"],
  ]);
});

test("an item takes along what is inside it, however little was read", (t) => {
  const stopAfter = readingClock(t);
  const inside = "\n  - c\n    d\n  - e\n\n    f\n\ntext\n\n- g";
  const numbers = "\n8. b\n8. c\n   8. d\n      e\n\n   f\n\ntext\n\n1. g";
  for (let steps = 1; steps < 40; steps++) {
    stopAfter(steps);
    const moved = inside.replace(/\n {2}/g, "\n    ");
    check(indentItems, [[`- a\n- b|${inside}`, `- a\n  - b|${moved}`]]);
    stopAfter(steps);
    const wanted = "\n10. b\n11. c\n    8. d\n       e\n\n    f\n\ntext\n\n1. g";
    check(
      () => ({ changes: { from: 4, insert: "\n8. x" }, userEvent: "input" }),
      [[`8. a|${numbers}`, `8. a|\n9. x${wanted}`]],
    );
    stopAfter(steps);
    check(indentItems, [["> 1. a\n> 2. b|\n> 3. c", "> 1. a\n>    1. b|\n> 2. c"]]);
  }
});

test("only a numbered list is read whole to be numbered", (t) => {
  readingClock(t)(1);
  const state = note(`- a|\n${"- b\n".repeat(500)}`);
  const read = treeOf(state, 0).length;
  assert.deepEqual(
    renumber(state.update({ changes: { from: 3, insert: "\n- c" }, userEvent: "input" })),
    [],
  );
  assert.equal(treeOf(state, 0).length, read);
  assert.ok(read < state.doc.length);
});

test("Tab does nothing where there is nothing to go inside of", () => {
  check(indentItems, [
    ["- a|\n- b", null],
    ["1. a\n- b|", null],
    ["text|", null],
    ["|", null],
    ["- a\n\ntext|", null],
  ]);
});

test("Tab takes along what is inside the item", () => {
  check(indentItems, [
    ["- a\n- b|\n  - c\n    d", "- a\n  - b|\n    - c\n      d"],
    ["- a\n- b|\n\n  more\n\n- c", "- a\n  - b|\n\n    more\n\n- c"],
    ["- a\n- b|\nlazy", "- a\n  - b|\nlazy"],
    ["- a\n- b\n  more|", "- a\n  - b\n    more|"],
    ["1. a\n2. b|\n   - c", "1. a\n   1. b|\n      - c"],
    ["- a\n- b|\n  > c", "- a\n  - b|\n    > c"],
    ["- a\n- b|\n  \n  c", "- a\n  - b|\n  \n    c"],
  ]);
});

test("Tab joins the list already inside, as one of its items", () => {
  check(indentItems, [
    ["- a\n  - x\n- b|", "- a\n  - x\n  - b|"],
    ["- a\n   * x\n- b|", "- a\n   * x\n   * b|"],
    ["1. a\n   1) x\n2. b|", "1. a\n   1) x\n   2) b|"],
    ["- a\n  1. x\n- b|", "- a\n  1. x\n  2. b|"],
    ["1. a\n   - x\n2. b|", "1. a\n   - x\n   - b|"],
    ["- a\n\t- x\n- b|", "- a\n\t- x\n    - b|"],
    ["- a\n \t- x\n- b|", "- a\n \t- x\n    - b|"],
    ["- a\n\n  10) x\n- b|", "- a\n\n  10) x\n  11) b|"],
  ]);
});

test("Tab moves every item selected, and each only once", () => {
  check(indentItems, [
    ["- a\n- |b\n- c|\n- d", "- a\n  - |b\n  - c|\n- d"],
    ["- a\n- |b\n  - c\n  - d|", "- a\n  - |b\n    - c\n    - d|"],
    ["- |a\n- b|", null],
    ["1. a\n2. |b\n3. c|\n4. d", "1. a\n   1. |b\n   2. c|\n2. d"],
  ]);
});

test("lists inside quotes move inside them", () => {
  check(indentItems, [
    ["> - a\n> - b|", "> - a\n>   - b|"],
    ["> - a\n>   - x\n> - b|", "> - a\n>   - x\n>   - b|"],
    ["> - a\n> - b|\n>   c", "> - a\n>   - b|\n>     c"],
    ["> 1. a\n> 2. b|\n> 3. c", "> 1. a\n>    1. b|\n> 2. c"],
    ["> > - a\n> > - b|", "> > - a\n> >   - b|"],
  ]);
  check(outdentItems, [
    ["> - a\n>   - b|", "> - a\n> - b|"],
    ["> - a|", null],
  ]);
});

test("Shift+Tab takes an item out of the one it is in", () => {
  check(outdentItems, [
    ["- a\n  - b|", "- a\n- b|"],
    ["- a\n  - b\n    - c|", "- a\n  - b\n  - c|"],
    ["- a\n  - b|\n    c", "- a\n- b|\n  c"],
    ["- a\n  1. b|", "- a\n- b|"],
    ["1. a\n   - b|\n2. d", "1. a\n2. b|\n3. d"],
    ["1. a\n   1. b|\n   2. c\n2. d", "1. a\n2. b|\n   2. c\n3. d"],
    ["- a\n\t- b|", "- a\n- b|"],
    ["- - a|", null],
    ["- a\n  - |b\n    - c|\n      - d", "- a\n- |b\n  - c|\n    - d"],
    ["- a|", null],
    ["text|", null],
  ]);
});

test("Enter in an empty item leaves the list", () => {
  check(leaveList, [
    ["- a\n- |", "- a\n\n|"],
    ["- a\n-|", "- a\n\n|"],
    ["- a\n-   |", "- a\n\n|"],
    ["- a\n  \n- |", "- a\n  \n|"],
    ["- |", "|"],
    ["- [ ] |", "|"],
    ["- a\n\n- |\n\n- b", "- a\n\n|\n\n- b"],
    ["1. a\n2. |\n3. c", "1. a\n\n|\n\n2. c"],
    ["- |\n- b", "|\n\n- b"],
    ["> - a\n> - |", "> - a\n>\n> |"],
    ["> - a\n> - |\n> - b", "> - a\n>\n> |\n>\n> - b"],
  ]);
});

test("Enter in an empty item inside another goes out of it", () => {
  check(leaveList, [
    ["- a\n  - |", "- a\n- |"],
    ["1. a\n   1. x\n   2. |", "1. a\n   1. x\n2. |"],
  ]);
});

test("Enter elsewhere is not leaving", () => {
  check(leaveList, [
    ["- a|", null],
    ["- |a", null],
    ["text|", null],
    ["|- |", null],
  ]);
  check(leaveQuote, [
    ["a >|", null],
    ["> a|", null],
    ["text|", null],
    ["|", null],
    ["|> |", null],
  ]);
});

test("Enter in an empty line of a quote leaves it", () => {
  check(leaveQuote, [
    ["> a\n> |", "> a\n\n|"],
    ["> a\n>|", "> a\n\n|"],
    ["> a\n>\n> |", "> a\n>\n|"],
    ["> |", "|"],
    ["> > |", "> |"],
    [">>|", ">|"],
    ["x\n> |", "x\n\n|"],
    ["> a\n> |\n> b", "> a\n\n|\n\n> b"],
  ]);
});

const typeOver = (insert) => (state) => ({
  changes: { from: state.selection.main.from, to: state.selection.main.to, insert },
  userEvent: insert ? "input.paste" : "delete",
});

test("a list numbers itself when its lines change", () => {
  check(typeOver(""), [
    ["1. a\n|2. b\n|3. c", "1. a\n|2. c"],
    ["|1. a\n|2. b\n3. c", "|1. b\n2. c"],
    ["5. a\n|6. b\n|7. c", "5. a\n|6. c"],
    ["1) a\n|2) b\n|3) c", "1) a\n|2) c"],
    ["1. a\n   1. x\n|   2. y\n|   3. z", "1. a\n   1. x\n|   2. z"],
    ["- a\n|- b\n|- c", "- a\n|- c"],
    ["1. a\n|2. b\n|3. c\n\t- x", "1. a\n|2. c\n\t- x"],
    ["|x\n|\n3. a\n4. b", "|\n3. a\n4. b"],
  ]);
  check(typeOver("8. x\n9. y\n"), [
    ["1. a\n|2. b", "1. a\n|2. x\n3. y\n4. b"],
    ["|1. a", "|8. x\n9. y\n10. a"],
  ]);
});

test("a number that gets longer or shorter takes along what is inside its item", () => {
  check(typeOver(""), [
    ["8. a\n|9. b\n|10. c\n    - d\n      e", "8. a\n|9. c\n   - d\n     e"],
    ["9. a\n|10. b\n|11. c\n    - d", "9. a\n|10. c\n    - d"],
  ]);
  check(typeOver(""), [
    [
      "8. a\n8. b\n8. c\n   8. d\n   8. e\n|   8. f\n|   8. g\n      h\n\n   i",
      "8. a\n9. b\n10. c\n    8. d\n    9. e\n|    10. g\n        h\n\n    i",
    ],
  ]);
});

test("two edits in the same list move its items once", () => {
  const edit = () => ({
    changes: [
      { from: 5, insert: "8. y\n" },
      { from: 10, insert: "8. z\n" },
    ],
    userEvent: "input",
  });
  check(edit, [["8. a\n8. b\n8. c\n   d|", "8. a\n9. y\n10. b\n11. z\n12. c\n    d|"]]);
});

test("numbers stay as they are while lines do not change", () => {
  assert.deepEqual(renumber(note("1. a|\n1. b").update({ changes: { from: 4, insert: "x" } })), []);
  check(typeOver("x"), [["1. a|\n1. b", "1. a|x\n1. b"]]);
  const state = note("1. a|\n1. b", renumbering);
  const loaded = state.update({ changes: { from: 0, insert: "1. z\n" } }).state;
  assert.equal(shown(loaded), "1. z\n1. a|\n1. b", "not an edit of the user's");
  const undone = state.update({
    changes: { from: 0, insert: "1. z\n" },
    userEvent: "undo",
  }).state;
  assert.equal(shown(undone), "1. z\n1. a|\n1. b");
  const moved = state.update({
    changes: { from: 0, insert: "1. z\n" },
    userEvent: "move.line",
  }).state;
  assert.equal(shown(moved), "1. z\n2. a|\n3. b");
});

test("a task is checked and unchecked", () => {
  check(toggleTask0, [
    ["- [ ] a|", "- [x] a|"],
    ["- [x] a|", "- [ ] a|"],
    ["- [X] a|", "- [ ] a|"],
    ["- a\n  1. [ ] b|", "- a\n  1. [x] b|"],
    ["- [ ] a\n  more|", "- [x] a\n  more|"],
    ["- [ ] a|\n- [ ] b", "- [x] a|\n- [ ] b"],
    ["- [ ] a\n- [ ] b|", "- [ ] a\n- [x] b|"],
    ["- [ ] a\n  - b|", null],
    ["- a|", null],
    ["text|", null],
  ]);
  assert.equal(toggleTask(note("- [ ] a|"), 0).userEvent, "input");
});

function toggleTask0(state) {
  return toggleTask(state, state.selection.main.head);
}

test("the caret never lands before a bullet", () => {
  const cases = [
    // text, where it lands, where it was, where it goes
    ["- a\n- b", 4, 7, 6],
    ["- a\n- b", 5, 6, 3],
    ["- a\n- b", 5, 7, 6],
    ["- a\n- b", 6, 7, 6],
    ["- a\n- b", 6, 6, 6],
    ["- a\n- b", 7, 6, 7],
    ["- a", 1, 2, 2],
    ["- [ ] a", 0, 7, 6],
    ["1. a", 0, 3, 0],
    ["  1. a", 0, 6, 2],
    ["- a\n  - b", 4, 9, 8],
    ["text", 0, 2, 0],
    ["- a\n  more", 4, 9, 4],
  ];
  for (const [text, pos, before, wanted] of cases) {
    assert.equal(snap(note(`${text}|`), pos, before), wanted, `${JSON.stringify(text)} at ${pos}`);
  }
});

test("the caret stays out of the indentation a block of code has in an item", () => {
  const text = "- ```\n  a\n\n  ```|";
  assert.equal(snap(note(text), 6, 5), 8);
  assert.equal(snap(note(text), 7, 8), 5, "left from the code, to the line above");
  assert.equal(snap(note(text), 8, 5), 8);
  assert.equal(snap(note(text), 10, 9), 10);
  assert.equal(snap(note("> ```\n> a|"), 6, 5), 6, "the marks of a quote show");
  assert.equal(snap(note("```\n  a|"), 4, 3), 4);
});

test("the parts of an item's first line", () => {
  const parts = (text) => {
    const state = note(text);
    const { indent, mark, content, box, ordered } = partsOf(
      state,
      itemAt(state, state.selection.main.head),
    );
    return [indent, mark.from, content, box?.from ?? null, ordered];
  };
  assert.deepEqual(parts("- a|"), [0, 0, 2, null, false]);
  assert.deepEqual(parts("-|"), [0, 0, 1, null, false]);
  assert.deepEqual(parts("-\ta|"), [0, 0, 2, null, false]);
  assert.deepEqual(parts("x\n\n   - a|"), [3, 6, 8, null, false]);
  assert.deepEqual(parts("> - a|"), [2, 2, 4, null, false]);
  assert.deepEqual(parts(">- a|"), [1, 1, 3, null, false]);
  assert.deepEqual(parts(">   - a|"), [2, 4, 6, null, false]);
  assert.deepEqual(parts("- - a|"), [2, 2, 4, null, false]);
  assert.deepEqual(parts("2. [x] a|"), [0, 0, 7, 3, true]);
});
