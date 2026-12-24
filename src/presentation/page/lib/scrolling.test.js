import assert from "node:assert/strict";
import { test } from "node:test";
import {
  glide,
  MIN_THUMB,
  STEP,
  scrollKeyDelta,
  scrollToShow,
  thumb,
  topFromThumb,
  wheelPixels,
} from "./scrolling.js";

test("the wheel, in each unit", () => {
  assert.equal(wheelPixels({ deltaY: 60, deltaMode: 0 }, 500), 60);
  assert.equal(wheelPixels({ deltaY: -2, deltaMode: 1 }, 500), -2 * STEP);
  assert.equal(wheelPixels({ deltaY: 1, deltaMode: 2 }, 500), 500);
});

test("a box scrolls only as far as it takes to show something", () => {
  const show = (top, scroll) =>
    scrollToShow({ top, bottom: top + 20 }, { scroll, height: 100, margin: 5, start: 40 });
  assert.equal(show(200, 150), 150, "it shows already");
  assert.equal(show(200, 195), 195, "just under the top");
  assert.equal(show(200, 196), 195);
  assert.equal(show(200, 500), 195);
  assert.equal(show(200, 125), 125, "just over the bottom");
  assert.equal(show(200, 124), 125);
  assert.equal(show(200, 0), 125);
  assert.equal(show(40, 30), 0, "the first line, with the room over it");
  assert.equal(show(41, 60), 36);
  const tall = { scroll: 60, height: 100, margin: 80, start: 40 };
  assert.equal(scrollToShow({ top: 50, bottom: 70 }, tall), 0, "never over the top");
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
