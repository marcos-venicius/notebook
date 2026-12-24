import assert from "node:assert/strict";
import { test } from "node:test";
import { KEY, sourceOf, typed, waitAfter, wordsIn } from "./writing.js";

const plain = (text) => ({ open: "", text, close: "" });
const LINE = {
  lead: "",
  pieces: [plain("a "), { open: "**", text: "bc", close: "**" }, plain(" d")],
};
const TITLE = { lead: "# ", pieces: [plain("Tea")] };

/** What shows, with marks in <> and styled pieces after their number. */
const shown = (line, count) => {
  const { isFormed, parts } = typed(line, count);
  const texts = parts.map(({ piece, text, isMark }) => {
    const raw = isMark ? `<${text}>` : text;
    return piece < 0 ? raw : `${piece}:${raw}`;
  });
  return `${isFormed ? "" : "raw "}${texts.join("|")}`;
};

test("a line is typed with its marks", () => {
  assert.equal(sourceOf(LINE), "a **bc** d");
  assert.equal(sourceOf(TITLE), "# Tea");
});

test("a format shows once it is closed, and its marks while the caret is there", () => {
  const steps = [
    "",
    "a",
    "0:a ",
    "0:a |*",
    "0:a |**",
    "0:a |**b",
    "0:a |**bc",
    "0:a |**bc*",
    "0:a |<**>|1:bc|<**>",
    "0:a |1:bc| ",
    "0:a |1:bc|2: d",
  ];
  assert.deepEqual(
    steps.map((_, count) => shown(LINE, count)),
    steps,
  );
});

test("a line takes its shape once what makes it is typed", () => {
  assert.equal(shown(TITLE, 0), "raw ");
  assert.equal(shown(TITLE, 1), "raw #");
  assert.equal(shown(TITLE, 2), "");
  assert.equal(shown(TITLE, 3), "T");
  assert.equal(shown(TITLE, 5), "0:Tea");
});

test("the end of a word or of a sentence takes longer", () => {
  assert.equal(waitAfter("a"), KEY);
  assert.equal(waitAfter(" "), KEY + 24);
  assert.equal(waitAfter(","), KEY + 120);
  assert.equal(waitAfter("."), KEY + 160);
  assert.equal(waitAfter(";"), KEY + 160);
});

test("words are counted as letters and digits in a row", () => {
  assert.equal(wordsIn("Pão, 2 ovos."), 3);
  assert.equal(wordsIn(" — "), 0);
  assert.equal(wordsIn(""), 0);
});
