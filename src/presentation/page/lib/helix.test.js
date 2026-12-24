import assert from "node:assert/strict";
import { test } from "node:test";
import { EditorSelection } from "../vendor/codemirror.js";
import {
  CHANGES,
  caretOf,
  extend,
  extendTo,
  lineOfCaret,
  MOTIONS,
  pasted,
  press,
  startOf,
  underCaret,
  visibleCaret,
} from "./helix.js";
import { isNormal, normal, setNormal } from "./mode.js";
import { note, shown } from "./support.test.js";
import { tableRules } from "./table.js";

/** A note whose text has a `|` of its own, with the selection from `anchor` to `head`. */
const noteAt = (text, anchor, head = anchor) => {
  const { state } = note("|", inNormal).update({ changes: { from: 0, insert: text } });
  return state.update({ selection: { anchor, head } }).state;
};

const inNormal = [normal.init(() => true), visibleCaret, tableRules];

/** What the keys, one after the other, make of `text`; null when the last does nothing. */
function keys(text, typed, extensions = inNormal) {
  let state = note(text, extensions);
  let pending = "";
  let spec = null;
  for (const key of typed) {
    const pressed = press(pending, key);
    pending = pressed.pending;
    if (pressed.action) {
      spec = CHANGES[pressed.action](state, key);
      state = spec ? state.update(spec).state : state;
    }
  }
  return spec && shown(state);
}

/** Checks what `typed` makes of each text. */
const check = (typed, cases) => {
  for (const [text, wanted] of cases) {
    assert.equal(keys(text, typed), wanted, JSON.stringify([typed, text]));
  }
};

test("a key is an action, the start of one, or nothing", () => {
  const of = (typed) => {
    let pressed = { pending: "", action: null };
    for (const key of typed) {
      pressed = press(pressed.pending, key);
    }
    return pressed.action ?? `${pressed.pending}…`;
  };
  const wanted = {
    h: "left",
    j: "down",
    k: "up",
    l: "right",
    w: "nextWord",
    b: "previousWord",
    i: "insert",
    a: "append",
    o: "open",
    d: "erase",
    "/": "find",
    gg: "first",
    ge: "last",
    gh: "lineStart",
    gl: "lineEnd",
    gs: "lineText",
    gn: "next",
    gp: "previous",
    miw: "word",
    maw: "wordAround",
    "mi(": "pair",
    'mi"': "pair",
    "mi*": "pair",
    "mi/": "pair",
    g: "g…",
    m: "m…",
    mi: "mi…",
    ma: "ma…",
    y: "copy",
    p: "paste",
    x: "lines",
    v: "select",
    u: "undo",
    U: "redo",
    z: "…",
    G: "…",
    é: "…",
    " ": "…",
    gx: "…",
    gxg: "g…",
    "ma(": "…",
    mix: "…",
    mi1: "…",
    "mi ": "…",
    mih: "…",
  };
  assert.deepEqual(Object.fromEntries(Object.keys(wanted).map((k) => [k, of(k)])), wanted);
});

test("h and l go over what shows", () => {
  check("l", [
    ["|ab", "a|b"],
    ["a|b", "ab|"],
    ["ab|\ncd", "ab\n|cd"],
    ["ab|", null],
    ["|a\u0301b", "a\u0301|b"],
    ["|👍🏽b", "👍🏽|b"],
    ["a| **b** c", "a **|b** c"],
    ["a **|b** c", "a **b**| c"],
    ["a|\n# T", "a\n# |T"],
    ["a|\n\nb", "a\n|\nb"],
    ["- a|\n- b", "- a\n- |b"],
    ["|ab|c", "ab|c"],
  ]);
  check("h", [
    ["a|b", "|ab"],
    ["|ab", null],
    ["ab|", "a|b"],
    ["a\n|b", "a|\nb"],
    ["a **|b** c", "a| **b** c"],
    ["a **b**| c", "a **|b** c"],
    ["# |T", null],
    ["a\n# |T", "a|\n# T"],
    ["a|bc|", "a|bc"],
  ]);
  check("hh", [["ab|c|", "|abc"]]);
});

test("h and l go over the fence that closes a block", () => {
  check("l", [
    ["```\na|\n```\nb", "```\na\n```\n|b"],
    ["```\na|\n```", null],
  ]);
  check("h", [
    ["```\na\n```\n|b", "```\na|\n```\nb"],
    ["```\n|a\n```", "```|\na\n```"],
  ]);
});

test("the caret is over the last character selected", () => {
  assert.equal(caretOf(note("a|bc|d")), 2);
  assert.equal(caretOf(note("a|b\n|d")), 2);
  assert.equal(caretOf(note("xy\n|abc|d")), 5);
  assert.equal(caretOf(note("a|b👍🏽|d")), 2);
  const back = note("abcd").update({ selection: { anchor: 3, head: 1 } }).state;
  assert.equal(caretOf(back), 1);
  assert.deepEqual(underCaret(note("|👍🏽b")), { from: 0, to: 4 });
  assert.deepEqual(underCaret(note("ab|\nc")), { from: 2, to: 2 });
  assert.deepEqual(underCaret(note("x\n|ab")), { from: 2, to: 3 });
});

test("g goes to the ends of the note and of the line", () => {
  check("gg", [
    ["ab\nc|d", "|ab\ncd"],
    ["# ab\nc|d", "# |ab\ncd"],
  ]);
  check("ge", [
    ["a|b\ncd", "ab\n|cd"],
    ["a|b\ncd\n", "ab\ncd\n|"],
    ["a|b\n- cd", "ab\n- |cd"],
  ]);
  check("gh", [
    ["x\n  a|b", "x\n|  ab"],
    ["**ab|c**", "**|abc**"],
    ["x|", "|x"],
  ]);
  check("gl", [
    ["|abc\nd", "ab|c\nd"],
    ["|a **bc**", "a **b|c**"],
    ["a\n|\nb", "a\n|\nb"],
  ]);
  check("gs", [
    ["  ab|c", "  |abc"],
    ["- [ ] ab|c", "- [ ] |abc"],
    ["  | ", "|   "],
  ]);
});

test("w selects up to the next word", () => {
  check("w", [
    ["|um dois", "|um |dois"],
    ["um do|is  três", "um do|is  |três"],
    ["u|m dois três", "u|m |dois três"],
    ["um| dois três", "um |dois |três"],
    ["um|  dois", "um|  |dois"],
    ["|foo(a)", "|foo|(a)"],
    ["fo|o(a)", "foo|(|a)"],
    ["|ba\u0301 c", "|ba\u0301 |c"],
    ["a |bc", "a |bc|"],
    ["a b|c", null],
    ["abc|", null],
    ["|", null],
    ["a|b\ncd e", "ab\n|cd |e"],
    ["ab|\ncd e", "ab\n|cd |e"],
    ["a|b\n\n  c", "ab\n\n|  |c"],
    ["a|b\n\n", null],
    ["|a **bc** d", "|a |**bc** d"],
    ["a **|bc** d", "a **|bc** |d"],
    ["|ba**cd**", "|ba|**cd**"],
    ["|a**bc**", "a**|bc|**"],
    ["a|\n- b c", "a\n- |b |c"],
    ["```\n|a\n```\nb", "```\na\n```\n|b|"],
    ["|um |dois", "um |dois|"],
  ]);
  check("ww", [["|um dois três", "um |dois |três"]]);
  check("wd", [
    ["|um dois", "|dois"],
    ["a **|b** c", "a |c"],
  ]);
});

test("b selects back to the start of a word", () => {
  check("b", [
    ["um do|is", "um |doi|s"],
    ["um |dois", "|um |dois"],
    ["um dois|", "um |dois|"],
    ["um  |  dois", "|um   | dois"],
    ["foo(|a)", "foo|(|a)"],
    ["|um", null],
    ["|", null],
    ["  |um", "|  |um"],
    ["um dois\n|a", "um |dois|\na"],
    ["um dois\n\n|", "um |dois|\n\n"],
    ["\n|a", null],
    ["a **b|c** d", "a **|bc|** d"],
    ["a **bc** |d", "a **|bc** |d"],
    ["a**|b**", "|a|**b**"],
    ["```\na\n```\n|b", "```\n|a|\n```\nb"],
  ]);
  check("bb", [["um dois |três", "|um |dois três"]]);
  check("bd", [["um |dois", "|dois"]]);
  const back = CHANGES.previousWord(note("um |dois", inNormal));
  assert.deepEqual(back.selection, { anchor: 3, head: 0 }, "the caret is on the side that moves");
});

test("w and b stop at a table, and go on in a cell", () => {
  const text = "x\n\n| a |\n|---|\n| b |\n\ny";
  const at = (pos) => noteAt(text, pos);
  const into = CHANGES.nextWord(at(0));
  assert.deepEqual(into, CHANGES.right(at(2)));
  const back = CHANGES.previousWord(at(text.length - 1));
  assert.deepEqual(back, CHANGES.left(at(text.length - 2)));
  const inCell = (cell) =>
    keys(
      cell,
      "w",
      normal.init(() => true),
    );
  assert.equal(inCell("|um dois"), "|um |dois");
  assert.equal(inCell("um doi|s"), null, "the next cell is not up to it");
});

test("x selects the line, and then the next one", () => {
  check("x", [
    ["a\nb|c\nd", "a\n|bc\n|d"],
    ["a\n|bc\n|d", "a\n|bc\nd|"],
    ["a\n|bc|\nd", "a\n|bc\n|d"],
    ["a|b\nc|d\ne", "|ab\ncd\n|e"],
    ["a|b\n|cd\ne", "|ab\n|cd\ne"],
    ["# a|b\nc", "|# ab\n|c"],
    ["a\n|\nb", "a\n|\n|b"],
    ["a\nb|c", "a\n|bc|"],
    ["a\n|bc|", null],
    ["|a\n|", null],
    ["|", null],
  ]);
  check("xd", [["a\n- b|c\nd", "a\n|d"]]);
});

test("x takes a block of code whole, unless it is all inside", () => {
  check("x", [
    ["```\na|b\nc\n```\nd", "```\n|ab\n|c\n```\nd"],
    ["```\n|ab\n|c\n```\nd", "```\n|ab\nc\n|```\nd"],
    ["```\nab\n|c\n|```\nd", "|```\nab\nc\n```\n|d"],
    ["```|\nab\n```\nd", "|```\nab\n```\n|d"],
    ["|x\n|```\nab\n```\nd", "|x\n```\nab\n```\n|d"],
    ["```\na|b\n```\nd|e\nf", "|```\nab\n```\nde\n|f"],
    ["```\na|b\n```\n|d", "|```\nab\n```\n|d"],
    ["```\na|b", "```\n|ab|"],
  ]);
});

const TABLE = "| a |\n|---|\n| b |";
const AROUND = `x\n\n${TABLE}\n\ny`;
const [TOP, END] = [3, 3 + TABLE.length];

test("x selects the text of a cell", () => {
  const inCell = normal.init(() => true);
  assert.equal(keys("um d|ois", "x", inCell), "|um dois|");
  assert.equal(keys("um d|ois", "xx", inCell), null);
});

test("x takes a table whole", () => {
  const of = (anchor, head) => {
    const state = noteAt(AROUND, anchor, head);
    const { main } = state.update(CHANGES.lines(state)).state.selection;
    return [main.from, main.to];
  };
  assert.deepEqual(of(2), [2, TOP], "the line above it alone");
  assert.deepEqual(of(2, TOP), [2, END + 1]);
  assert.deepEqual(of(END + 1), [END + 1, END + 2]);
  assert.deepEqual(of(TOP, END), [TOP, END + 1]);
  assert.deepEqual(of(TOP, END + 1), [TOP, END + 2]);
});

/** What the actions make of `text` in SELECT, with the caret on the side marked by its place. */
function selecting(text, ...actions) {
  let state = note(text, inNormal);
  state = state.update(extendTo(state, caretOf(state))).state;
  for (const action of actions) {
    const spec = extend(state, action);
    state = spec ? state.update(spec).state : state;
  }
  const { anchor, head } = state.selection.main;
  return `${shown(state)}${head < anchor ? " <" : ""}`;
}

test("in SELECT the motions extend the selection", () => {
  const cases = [
    [["ab|cd"], "ab|c|d"],
    [["ab|\ncd"], "ab|\n|cd"],
    [["ab|"], "ab|"],
    [["|abc", "right"], "|ab|c"],
    [["|a\u0301👍🏽c", "right"], "|a\u0301👍🏽|c"],
    [["|ab\ncd", "right", "right"], "|ab\n|cd"],
    [["|ab\ncd", "right", "right", "right"], "|ab\nc|d"],
    [["ab|cd", "left"], "a|bc|d <"],
    [["ab|cd", "left", "left"], "|abc|d <"],
    [["ab|cd", "left", "right"], "ab|c|d"],
    [["ab|cd", "left", "right", "right"], "ab|cd|"],
    [["ab|cd", "right", "left", "left"], "a|bc|d <"],
    [["a|bc|d", "right"], "a|bcd|"],
    [["|um dois três", "nextWord", "nextWord"], "|um dois |três"],
    [["um |dois", "previousWord"], "|um d|ois <"],
    [["um doi|s", "nextWord"], "um doi|s|"],
    [["ab\nc|d\nef", "first"], "|ab\ncd|\nef <"],
    [["ab\nc|d\nef", "last"], "ab\nc|d\ne|f"],
    [["ab|cd", "lineStart"], "|abc|d <"],
    [["a|bcd", "lineEnd"], "a|bcd|"],
    [["  ab|c", "lineText"], "  |abc| <"],
    [["a |**b** c", "right"], "a **|b** |c"],
    [["```\n|a\n```\nb", "right", "right"], "```\n|a\n```\nb|"],
  ];
  for (const [[text, ...actions], wanted] of cases) {
    assert.equal(selecting(text, ...actions), wanted, JSON.stringify([text, actions]));
  }
});

test("a selection keeps the column up and down go by", () => {
  const { main } = extendTo(note("|ab", inNormal), 1, 70).selection;
  assert.deepEqual([main.anchor, main.head, main.goalColumn], [0, 2, 70]);
  const back = extendTo(note("a|b", inNormal), 0, 70).selection.main;
  assert.deepEqual([back.anchor, back.head, back.goalColumn], [2, 0, 70]);
  assert.equal(extendTo(note("|ab", inNormal), 1).userEvent, "select");
  assert.equal(extendTo(note("|x\n# T", inNormal), 2).selection.main.head, 5, "off what is hidden");
});

test("in SELECT a table is one thing to go over", () => {
  const whole = noteAt(AROUND, 0, END);
  assert.equal(startOf(whole, true), END);
  assert.equal(startOf(whole, false), TOP);
  assert.equal(startOf(noteAt(AROUND, 0), true), 0);
  const after = (state, action) => {
    const { main } = state.update(extend(state, action)).state.selection;
    return [main.anchor, main.head];
  };
  assert.deepEqual(after(whole, "right"), [0, END + 2]);
  assert.deepEqual(after(whole, "left"), [0, TOP]);
  assert.deepEqual(after(whole, "nextWord"), [0, AROUND.length]);
  assert.deepEqual(after(noteAt(AROUND, 0, TOP), "right"), [0, END]);
});

test("the motions are those that only move", () => {
  assert.deepEqual(MOTIONS, {
    left: false,
    right: true,
    up: false,
    down: true,
    previousWord: false,
    nextWord: true,
    first: false,
    last: true,
    lineStart: false,
    lineEnd: true,
    lineText: false,
  });
});

test("p pastes after the selection, and whole lines under it", () => {
  const paste = (text, clip, extensions = inNormal) => {
    const state = note(text, extensions);
    const spec = pasted(state, clip);
    return spec && shown(state.update(spec).state);
  };
  const cases = [
    ["a|bc", "xy", "ab|xy|c"],
    ["ab|\ncd", "xy", "ab|xy|\ncd"],
    ["|", "xy", "|xy|"],
    ["a|bc|d", "xy", "abc|xy|d"],
    ["a|b\ncd", "xy\n", "ab\n|xy\n|cd"],
    ["|ab\n|cd", "xy\n", "ab\n|xy\n|cd"],
    ["|ab|\ncd", "x\ny\n", "ab\n|x\ny\n|cd"],
    ["ab\nc|d", "xy\n", "ab\ncd\n|xy|"],
    ["ab\n|", "xy\n", "ab\n\n|xy|"],
    ["a|b", "x\ny", "ab|x\ny|"],
    ["a|b", "x\r\ny\rz", "ab|x\ny\nz|"],
    ["a|bc", "x ", "ab|x |c"],
    ["a|b", "", null],
  ];
  for (const [text, clip, wanted] of cases) {
    assert.equal(paste(text, clip), wanted, JSON.stringify([text, clip]));
  }
  const inCell = normal.init(() => true);
  assert.equal(paste("a|bc", "x\n", inCell), "ab|x|c");
  assert.equal(paste("a|bc", "x  \n  y\n\nz\n", inCell), "ab|x y z|c");
  assert.equal(paste("a|bc", "x ", inCell), "ab|x |c");
  assert.equal(paste("a|bc", "x\ny", inCell), "ab|x y|c");
  assert.equal(paste("a|bc", "x\n  ", inCell), "ab|x|c");
  assert.equal(paste("a|bc", "\n", inCell), null);
  assert.equal(pasted(note("|", inNormal), "x").userEvent, "input.paste");
});

test("miw and maw select the word", () => {
  check("miw", [
    ["um do|is três", "um |dois| três"],
    ["|um dois", "|um| dois"],
    ["um doi|s", "um |dois|"],
    ["ação|_1 b", "|ação_1| b"],
    ["a, |-- b", "a, |--| b"],
    ["ba\u0301|c", "|ba\u0301c|"],
    ["foo|() a", "foo|()| a"],
    ["a| b", null],
    ["ab|", null],
    ["|", null],
    ["a **bo|ld** c", "a **|bold** c".replace("** c", "|** c")],
    ["_a|b_", "_|ab|_"],
    ["a**b|c**d", "a**|bc|**d"],
    ["a|b**cd**", "|ab|**cd**"],
    ["x\nab|c\ny", "x\n|abc|\ny"],
  ]);
  check("maw", [
    ["um d|ois  três", "um |dois  |três"],
    ["um  doi|s", "um|  dois|"],
    ["um|a", "|uma|"],
    ["a b|c, d", "a| bc|, d"],
    ["a| b", null],
  ]);
});

test("mi selects inside a pair", () => {
  check("mi(", [
    ["a (b (c) d|) e", "a (|b (c) d|) e"],
    ["a (b| (c) d) e", "a (|b (c) d|) e"],
    ["a |(b) c", "a (|b|) c"],
    ["a (b|) c", "a (|b|) c"],
    ["(a\nb|c\nd)", "(|a\nbc\nd|)"],
    ["(a) b|c", null],
    ["a|b (c)", null],
    ["(a|b", null],
    ["a|b)", null],
    ["(|)", "(|)"],
  ]);
  check("mi)", [["(a|b)", "(|ab|)"]]);
  check("mi]", [["[a|b]", "[|ab|]"]]);
  check("mi{", [["{a|b}", "{|ab|}"]]);
  check("mi>", [["<a|b>", "<|ab|>"]]);
  check('mi"', [
    ['x\na "b|c" d', 'x\na "|bc|" d'],
    ['"|bc"', '"|bc|"'],
    ['"b" |c', null],
    ['b| "c"', null],
    ['"b|\n"', null],
    ['"b|c" d "e"', '"|bc|" d "e"'],
    ['"a" "b|"', null],
    ['|"a"', null],
  ]);
  check("mi*", [["**a|b**", "**|ab|**"]]);
});

test("d deletes the selection, or what the caret is over", () => {
  check("d", [
    ["a|bc|d", "a|d"],
    ["a|bc", "a|c"],
    ["|👍🏽b", "|b"],
    ["ab|\ncd", "ab|cd"],
    ["ab|", null],
    ["|", null],
    ["|a\n\n|b", "|b"],
    ["a **|b** c", "a | c"],
    ["a **|b|** c", "a | c"],
    ["a **|b|c** d", "a **|c** d"],
    ["a **b|c|** d", "a **b**| d"],
    ["a ***|b|*** d", "a | d"],
    ["a <u>**|b|**</u> d", "a | d"],
    ["a `|b|` d", "a | d"],
    ["a [|b|](c) d", "a | d"],
    ["a **|b** c| d", "a | d"],
    ["a |**b|** d", "a | d"],
  ]);
  check("miwd", [["um **do|is** três", "um | três"]]);
  const event = (text) => CHANGES.erase(note(text, inNormal)).userEvent;
  assert.equal(event("|a"), "delete.selection");
  assert.equal(event("a|\nb"), "delete.forward");
});

test("d never joins text with a table or a fence", () => {
  const table = "| a |\n|---|\n| b |";
  const state = note("x", inNormal).update({ changes: { from: 1, insert: `\n${table}` } }).state;
  const above = state.update({ selection: { anchor: 1 } }).state;
  const spec = CHANGES.erase(above);
  assert.deepEqual(spec, { selection: { anchor: 2 }, userEvent: "select" });
  check("d", [["```\na|\n```", "```\na|\n```"]]);
  assert.equal(
    keys(
      "ab|\ncd",
      "d",
      normal.init(() => true),
    ),
    "ab|cd",
    "in a cell",
  );
});

test("i and a say where to write", () => {
  check("i", [
    ["a|b", "a|b"],
    ["a|bc|d", "a|bcd"],
  ]);
  check("a", [
    ["a|bc", "ab|c"],
    ["ab|\nc", "ab|\nc"],
    ["a|bc|d", "abc|d"],
  ]);
  // The end of a format is still inside it, once out of NORMAL.
  assert.deepEqual(CHANGES.append(note("**|a**", inNormal)).selection, { anchor: 3, head: 3 });
  assert.equal(CHANGES.append(note("|a", inNormal)).userEvent, "select");
});

test("o opens a line under the one of the caret", () => {
  const of = (text) => lineOfCaret(note(text, inNormal));
  assert.deepEqual(of("a|b\nc"), { to: 2, isBare: false });
  assert.deepEqual(of("a\n- |\nc"), { to: 4, isBare: true });
  assert.deepEqual(of("a\n|\nc"), { to: 2, isBare: true });
  assert.deepEqual(of("```\n|\n```"), { to: 4, isBare: false }, "a block has its own rules");
});

test("the caret stays off what is hidden", () => {
  const go = (text, to, spec = {}, extensions = inNormal) => {
    const state = note(text, extensions);
    return shown(state.update({ selection: { anchor: to }, ...spec }).state);
  };
  assert.equal(go("# T|", 0), "# |T");
  assert.equal(go("a\n# |T", 2), "a|\n# T", "going back, to the line above");
  assert.equal(go("# |T", 0), "# |T");
  assert.equal(go("|a **b** c", 2), "a **|b** c");
  assert.equal(go("a **|b** c", 3), "a| **b** c");
  assert.equal(go("a **|b** c", 1), "a| **b** c");
  assert.equal(go("a b|", 1), "a| b");
  assert.equal(go("a\n# Tab|", 2), "a\n# |Tab");
  assert.equal(go("|a **b**", undefined, { selection: { anchor: 0, head: 3 } }), "|a *|*b**");
  assert.equal(go("# T|", 0, {}, [normal, visibleCaret]), "|# T", "only in NORMAL");
  assert.equal(go("|x", 0, { changes: { from: 0, to: 1, insert: "# T" } }), "# |T");
  const typed = { changes: { from: 9, insert: "x" }, selection: { anchor: 2 } };
  assert.equal(go("a **|b** c", 2, typed), "a **|b** cx", "with a change it goes on");
  const table = "x\n\n| **a** |\n|---|\n| b |";
  const above = note("|", inNormal).update({ changes: { from: 0, insert: table } }).state;
  const inCell = above.update({ selection: { anchor: 5 } }).state;
  assert.equal(inCell.selection.main.head, 5, "a cell has its own");
});

test("going to NORMAL takes the caret off the marks", () => {
  const state = note("a **|", [normal, visibleCaret]);
  assert.equal(isNormal(state), false);
  const now = note("|# T", [normal, visibleCaret]).update({ effects: setNormal.of(true) }).state;
  assert.equal(shown(now), "# |T");
  const under = note("a\n|# T", [normal, visibleCaret]);
  assert.equal(shown(under.update({ effects: setNormal.of(true) }).state), "a\n# |T");
});

test("up and down keep the column they are in", () => {
  const selection = EditorSelection.create([EditorSelection.cursor(1, 0, undefined, 70)]);
  const { state } = note("|ab", inNormal).update({ selection });
  assert.equal(state.selection.main.goalColumn, 70);
});
