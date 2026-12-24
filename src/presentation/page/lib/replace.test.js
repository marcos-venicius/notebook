import assert from "node:assert/strict";
import { test } from "node:test";
import { replacement } from "./replace.js";

test("only what differs is replaced", () => {
  assert.deepEqual(replacement("one two three", "one 2 three"), { from: 4, to: 7, insert: "2" });
  assert.deepEqual(replacement("ab", "axb"), { from: 1, to: 1, insert: "x" });
  assert.deepEqual(replacement("axb", "ab"), { from: 1, to: 2, insert: "" });
  assert.deepEqual(replacement("ab", "cb"), { from: 0, to: 1, insert: "c" });
  assert.deepEqual(replacement("ab", "ac"), { from: 1, to: 2, insert: "c" });
});

test("the start and the end never overlap", () => {
  assert.deepEqual(replacement("aa", "aaa"), { from: 2, to: 2, insert: "a" });
  assert.deepEqual(replacement("aaa", "aa"), { from: 2, to: 3, insert: "" });
  assert.deepEqual(replacement("aba", "ababa"), { from: 3, to: 3, insert: "ba" });
});

test("nothing in common, or nothing at all", () => {
  assert.deepEqual(replacement("", "a"), { from: 0, to: 0, insert: "a" });
  assert.deepEqual(replacement("a", ""), { from: 0, to: 1, insert: "" });
  assert.deepEqual(replacement("same", "same"), { from: 4, to: 4, insert: "" });
});
