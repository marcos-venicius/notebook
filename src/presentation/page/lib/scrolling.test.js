import assert from "node:assert/strict";
import { test } from "node:test";
import {
  glide,
  MIN_THUMB,
  STEP,
  scrollKeyDelta,
  thumb,
  topFromThumb,
  wheelPixels,
} from "./scrolling.js";

test("the wheel, in each unit", () => {
  assert.equal(wheelPixels({ deltaY: 60, deltaMode: 0 }, 500), 60);
  assert.equal(wheelPixels({ deltaY: -2, deltaMode: 1 }, 500), -2 * STEP);
  assert.equal(wheelPixels({ deltaY: 1, deltaMode: 2 }, 500), 500);
});

test("a turn of the wheel slows down until it is there", () => {
  assert.equal(glide(0, 100), 30);
  assert.equal(glide(100, 0), 70);
  assert.equal(glide(99, 100), 100);
  assert.equal(glide(8, 10), 9);
  assert.equal(glide(10, 8), 9);
  assert.equal(glide(5, 5), 5);
});

test("keys", () => {
  assert.equal(STEP, 40);
  assert.equal(scrollKeyDelta("ArrowDown", 400), 40);
  assert.equal(scrollKeyDelta("ArrowUp", 400), -40);
  assert.equal(scrollKeyDelta("PageDown", 400), 360);
  assert.equal(scrollKeyDelta("PageUp", 400), -360);
  assert.equal(scrollKeyDelta("PageDown", 50), 40, "never less than a step");
  assert.equal(scrollKeyDelta("End", 400), Number.POSITIVE_INFINITY);
  assert.equal(scrollKeyDelta("Home", 400), Number.NEGATIVE_INFINITY);
  assert.equal(scrollKeyDelta("a", 400), null);
});

test("the thumb", () => {
  assert.equal(thumb(0, 5, 10, 400), null);
  assert.equal(thumb(0, 10, 10, 400), null);
  assert.deepEqual(thumb(0, 40, 10, 400), { size: 100, position: 0 });
  assert.deepEqual(thumb(30, 40, 10, 400), { size: 100, position: 300 });
  assert.deepEqual(thumb(15, 40, 10, 400), { size: 100, position: 150 });
  assert.deepEqual(thumb(0, 1_000_000, 30, 400), { size: MIN_THUMB, position: 0 });
  assert.equal(thumb(0, 11, 10, 10).size, 10);
});

test("dragging the thumb", () => {
  assert.equal(topFromThumb(0, 40, 10, 400), 0);
  assert.equal(topFromThumb(150, 40, 10, 400), 15);
  assert.equal(topFromThumb(999, 40, 10, 400), 30);
  assert.equal(topFromThumb(-5, 40, 10, 400), 0);
  assert.equal(topFromThumb(100, 5, 10, 400), 0);
  assert.equal(topFromThumb(5, 40, 10, 10), 0, "a track too short for anything but the thumb");
});
