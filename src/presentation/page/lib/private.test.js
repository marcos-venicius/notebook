import assert from "node:assert/strict";
import { test } from "node:test";
import { isWord } from "./private.js";

test("only the word shows a locked note", () => {
  for (const text of ["unlock", " Unlock ", "UNLOCK"]) {
    assert.equal(isWord(text), true, text);
  }
  for (const text of ["", "unloc", "unlock it", "un lock"]) {
    assert.equal(isWord(text), false, text);
  }
});
