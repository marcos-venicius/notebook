import assert from "node:assert/strict";
import { test } from "node:test";
import { columnsIn, cutOf } from "./columns.js";

test("columns come as they fit", () => {
  // Two are 60 em wide, with 2.2 on each side.
  assert.equal(columnsIn(643, 10, -1, false).count, 1);
  assert.deepEqual(columnsIn(644, 10, -1, false), { count: 2, width: 280 });
  assert.deepEqual(columnsIn(1064, 10, -1, false), { count: 3, width: 940 / 3 });
  assert.equal(columnsIn(100, 10, -1, false).count, 1);
});

test("there is one column at 100% and closer", () => {
  assert.deepEqual(columnsIn(5000, 10, 0, false), { count: 1, width: 4956 });
  assert.equal(columnsIn(5000, 10, 3, false).count, 1);
});

test("there is one column in full width", () => {
  assert.deepEqual(columnsIn(5000, 10, -9, true), { count: 1, width: 4956 });
});

const parts = (...all) => all.map(([top, bottom]) => ({ top, bottom }));

test("a column ends with a whole line", () => {
  const lines = parts([0, 20], [20, 40], [40, 60]);
  assert.equal(cutOf(lines, 50), 40);
  assert.equal(cutOf(lines, 40), 40);
  assert.equal(cutOf(lines, 39), 20);
  assert.equal(cutOf(lines, 19), null);
  assert.equal(cutOf([], 19), null);
});

test("pieces of a line stay together", () => {
  // The first line has a piece that ends over the others.
  assert.equal(cutOf(parts([0, 12], [2, 20], [20, 40]), 15), null);
  assert.equal(cutOf(parts([0, 12], [2, 20], [20, 40]), 30), 20);
  // A little over or under is still the same place.
  assert.equal(cutOf(parts([0, 20], [17, 40]), 30), 20);
  assert.equal(cutOf(parts([0, 20], [16, 40]), 30), null);
  assert.equal(cutOf(parts([0, 20], [10, 23]), 21), 20);
  assert.equal(cutOf(parts([0, 20], [10, 24]), 21), null);
});
