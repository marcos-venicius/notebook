import assert from "node:assert/strict";
import { test } from "node:test";
import { HOLD, IDLE, lockStep, revealStep, Uses } from "./private.js";

test("a second to show a note, and five minutes until it hides", () => {
  assert.equal(HOLD, 1000);
  assert.equal(IDLE, 300_000);
});

test("a hidden note does not stop being private", () => {
  const open = { path: "a.md", locked: false };
  const locked = { path: "work/b.md", locked: true };
  const tab = (path, hidden) => ({ path, hidden });
  assert.equal(lockStep(open, []), "toggle");
  assert.equal(lockStep(locked, [tab("a.md", false), tab("work/b.md", false)]), "toggle");
  assert.equal(lockStep(locked, [tab("a.md", false), tab("work/b.md", true)]), "show_first");
  assert.equal(lockStep(locked, []), "show_first", "in no tab");
});

test("a note with no file in the notes folder is not made private", () => {
  assert.equal(lockStep({ path: null, locked: false }, []), "no_file");
});

test("Alt+L shows a private note, held, and hides it at once", () => {
  assert.equal(revealStep({ locked: true, hidden: true }), "hold");
  assert.equal(revealStep({ locked: true, hidden: false }), "hide");
  assert.equal(revealStep({ locked: false, hidden: false }), null);
});

const shown = (id) => ({ id, locked: true, hidden: false });

test("each private note that shows has a time of its own", () => {
  const uses = new Uses();
  uses.keep([shown(1)], 0);
  uses.keep([shown(1), shown(2)], 1000);
  assert.deepEqual(uses.due(IDLE - 1), []);
  assert.deepEqual(uses.due(IDLE), [1]);
  assert.deepEqual(uses.due(IDLE + 1000), [1, 2]);
});

test("using a note counts its time from the start again", () => {
  const uses = new Uses();
  uses.keep([shown(1), shown(2)], 0);
  uses.touch(1, 1000);
  assert.deepEqual(uses.due(IDLE), [2]);
  assert.deepEqual(uses.due(IDLE + 1000), [1, 2]);
});

test("a use after the time is over is too late, as when the computer wakes up", () => {
  const uses = new Uses();
  uses.keep([shown(1)], 0);
  uses.touch(1, IDLE);
  assert.deepEqual(uses.due(IDLE), [1]);
});

test("only a private note that shows is counted", () => {
  const uses = new Uses();
  uses.keep(
    [
      { id: 1, locked: false, hidden: false },
      { id: 2, locked: true, hidden: true },
    ],
    0,
  );
  uses.touch(1, 0);
  assert.deepEqual(uses.due(IDLE), []);
  uses.keep([shown(1)], 0);
  uses.keep([{ id: 1, locked: true, hidden: true }], 10);
  assert.deepEqual(uses.due(IDLE), [], "hidden meanwhile");
  uses.keep([shown(1)], 20);
  assert.deepEqual(uses.due(IDLE), [], "shown again, from the start");
  assert.deepEqual(uses.due(IDLE + 20), [1]);
});
