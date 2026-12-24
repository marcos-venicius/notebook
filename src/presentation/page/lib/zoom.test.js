import assert from "node:assert/strict";
import { test } from "node:test";
import { percentOf, scaleOf, wheelSteps } from "./zoom.js";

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
