import assert from "node:assert/strict";
import { test } from "node:test";
import { GLIDE, percentOf, scaleAt, scaleOf, wheelSteps } from "./zoom.js";

test("each step is a tenth more", () => {
  assert.equal(scaleOf(0), 1);
  assert.equal(scaleOf(1), 1.1);
  assert.deepEqual([-7, -1, 0, 1, 2, 12].map(percentOf), [51, 91, 100, 110, 121, 314]);
});

test("there is always some size left", () => {
  assert.equal(percentOf(-90), 1);
  assert.equal(percentOf(60), 30448);
});

test("a wheel makes a step at each notch", () => {
  const pixels = (deltaY) => ({ deltaY, deltaMode: 0 });
  assert.deepEqual(wheelSteps(0, pixels(-120)), { steps: 1, rest: 0 });
  assert.deepEqual(wheelSteps(0, pixels(50)), { steps: -1, rest: 0 });
  assert.deepEqual(wheelSteps(0, pixels(-50)), { steps: 1, rest: 0 });
  assert.deepEqual(wheelSteps(0, pixels(20)), { steps: 0, rest: 20 });
  assert.deepEqual(wheelSteps(20, pixels(20)), { steps: 0, rest: 40 });
  assert.deepEqual(wheelSteps(40, pixels(20)), { steps: -1, rest: 0 });
  assert.deepEqual(wheelSteps(40, pixels(-20)), { steps: 0, rest: 20 });
  assert.deepEqual(wheelSteps(0, { deltaY: 1, deltaMode: 1 }), { steps: -1, rest: 0 });
  assert.deepEqual(wheelSteps(0, { deltaY: -1, deltaMode: 1 }), { steps: 1, rest: 0 });
});

test("a zoom goes smoothly to the next, faster at first", () => {
  const near = (value, wanted) => assert.ok(Math.abs(value - wanted) < 1e-9, `${value}`);
  near(scaleAt(1, 4, 0), 1);
  near(scaleAt(1, 4, GLIDE / 2), 4 ** (7 / 8));
  near(scaleAt(4, 1, GLIDE / 2), 4 ** (1 / 8));
  assert.equal(scaleAt(1, 4, GLIDE), 4);
  assert.equal(scaleAt(1, 4, GLIDE * 3), 4);
  assert.equal(GLIDE, 160);
});
