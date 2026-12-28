import assert from "node:assert/strict";
import { test } from "node:test";

import { dragged, whole, zoomed } from "./viewer.js";

const stage = { width: 1064, height: 564 };
const small = { width: 100, height: 50 };
/** Twice as wide as there is room for. */
const wide = { width: 2000, height: 100 };
const middle = { x: 0, y: 0 };

test("an image first shows whole, at its own size at most", () => {
  assert.deepEqual(whole(small, stage), { scale: 1, x: 0, y: 0 });
  assert.deepEqual(whole(wide, stage), { scale: 0.5, x: 0, y: 0 });
  assert.equal(whole({ width: 100, height: 1000 }, stage).scale, 0.5);
});

test("it gets nearer and farther, between whole and 20 times that", () => {
  const start = whole(wide, stage);
  assert.equal(zoomed(start, wide, stage, 1, middle).scale, 0.55);
  assert.equal(zoomed(start, wide, stage, -1, middle).scale, 0.5);
  assert.equal(zoomed(start, wide, stage, 99, middle).scale, 10);
});

test("what is under the pointer stays there", () => {
  const start = { scale: 2, x: 100, y: -40 };
  const image = { width: 2000, height: 2000 };
  const point = { x: 300, y: 200 };
  const near = zoomed(start, image, stage, 2, point);
  const under = ({ scale, x, y }) => [(point.x - x) / scale, (point.y - y) / scale];
  assert.deepEqual(
    under(near).map((n) => n.toFixed(6)),
    under(start).map((n) => n.toFixed(6)),
  );
});

/** `sight` with no -0, which is the same place as 0. */
const plain = ({ scale, x, y }) => ({ scale, x: x + 0, y: y + 0 });

test("an image is dragged only as far as its edges", () => {
  const image = { width: 1000, height: 200 };
  const near = { scale: 2, x: 0, y: 0 };
  assert.deepEqual(plain(dragged(near, image, stage, 10, 0)), { scale: 2, x: 10, y: 0 });
  assert.deepEqual(plain(dragged({ ...near, x: 10 }, image, stage, -30, 0)), {
    scale: 2,
    x: -20,
    y: 0,
  });
  assert.deepEqual(plain(dragged(near, image, stage, 9999, 9999)), { scale: 2, x: 468, y: 0 });
  assert.deepEqual(plain(dragged(near, image, stage, -9999, -9999)), { scale: 2, x: -468, y: 0 });
  const tall = { width: 200, height: 1000 };
  assert.deepEqual(plain(dragged({ ...near, y: 5 }, tall, stage, 0, 10)), {
    scale: 2,
    x: 0,
    y: 15,
  });
});

test("getting farther brings an image back to the middle", () => {
  const image = { width: 1000, height: 500 };
  const aside = { scale: 1.1, x: 18, y: 0 };
  assert.deepEqual(plain(zoomed(aside, image, stage, -9, middle)), { scale: 1, x: 0, y: 0 });
});
