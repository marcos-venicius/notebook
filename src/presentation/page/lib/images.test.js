import assert from "node:assert/strict";
import { test } from "node:test";

import {
  canBring,
  dropPlace,
  insertImages,
  isForRust,
  markdownOf,
  noteFolder,
  replaceAddress,
  setFolder,
  sourceOf,
} from "./images.js";
import { lookOf } from "./look.js";
import { after, note } from "./support.test.js";
import { tableRules } from "./table.js";

/** The images of a note, as they look. */
function images(text) {
  const state = note(text, noteFolder);
  return lookOf(state, [{ from: 0, to: state.doc.length }]).map(
    ({ kind, from, to, name, address }) => [kind, from, to, name, address].filter((v) => v != null),
  );
}

test("an image takes the place of its Markdown", () => {
  assert.deepEqual(images("![a *b*](c.png)\n\n|"), [["image", 0, 15, "a *b*", "c.png"]]);
  assert.deepEqual(images('x ![](<a b.png> "T")\n\n|'), [["image", 2, 20, "", "a b.png"]]);
});

test("only what is around an address is taken from it", () => {
  assert.deepEqual(images("![](a<b>)\n\n|"), [["image", 0, 9, "", "a<b>"]]);
});

test("with the caret in it, or on two lines, its Markdown shows before it", () => {
  assert.deepEqual(images("![a|](b)"), [
    ["style", 0, 7, "mark"],
    ["image", 7, 7, "a", "b"],
  ]);
  assert.deepEqual(images("![a\nb](c)\n\n|"), [
    ["style", 0, 9, "mark"],
    ["image", 9, 9, "a\nb", "c"],
  ]);
});

test("an image with its address elsewhere, or in code, is plain text", () => {
  assert.deepEqual(images("![a][b]\n\n|"), []);
  assert.equal(
    images("`![a](b)`\n\n|").some(([kind]) => kind === "image"),
    false,
  );
});

test("the folder of a note can change", () => {
  const state = note("|", noteFolder);
  assert.equal(state.field(noteFolder), null);
  const moved = state.update({ effects: setFolder.of("b") }).state;
  assert.equal(moved.field(noteFolder), "b");
  assert.equal(moved.update({ selection: { anchor: 0 } }).state.field(noteFolder), "b");
});

test("where an image is asked for", () => {
  assert.equal(
    sourceOf("b c", "notebook://a&b.png"),
    "/image?folder=b%20c&address=notebook%3A%2F%2Fa%26b.png",
  );
  for (const address of ["a.png", "../a.png", "/a.png", "FILE:///a.png", "./a:b.png"]) {
    assert.equal(sourceOf("", address), `/image?folder=&address=${encodeURIComponent(address)}`);
  }
  for (const address of ["", "data:image/png,a", "x-1+y.z:a", "https:a"]) {
    assert.equal(sourceOf("", address), null, address);
  }
  for (const address of ["https://a.b/c.png", "HTTP://a.b"]) {
    assert.equal(sourceOf("", address), address);
    assert.equal(sourceOf(null, address), null, "of a note that is hidden");
  }
  assert.equal(sourceOf(null, "a.png"), null);
});

test("what can be brought into Notebook", () => {
  assert.equal(canBring("../a.png", true), true);
  assert.equal(canBring("../a.png", false), false);
  assert.equal(canBring("notebook://a.png", true), false);
  assert.equal(canBring("https://a.b/c.png", false), true);
  assert.equal(canBring("HTTP://a.b/c.png", false), true);
  assert.equal(canBring("x https://a.b", false), false);
  assert.equal(canBring("data:image/png,a", false), false);
});

test("Rust reads what was copied when it is no text", () => {
  const copied = (data) => ({
    types: Object.keys(data),
    getData: (type) => data[type] ?? "",
  });
  assert.equal(isForRust(copied({})), true);
  assert.equal(isForRust(copied({ "text/html": "<img>" })), true);
  assert.equal(isForRust(copied({ "text/plain": "a", "text/uri-list": "" })), true);
  assert.equal(isForRust(copied({ "text/plain": "a" })), false);
  assert.equal(isForRust(copied({ "text/plain": "a", "text/uri-list": "https://a.b" })), false);
});

test("images are put where the caret is, or where they were dropped", () => {
  const put =
    (at, ...names) =>
    (state) =>
      insertImages(state, names, at);
  assert.equal(markdownOf(["a.png", "b.gif"]), "![](notebook://a.png) ![](notebook://b.gif)");
  assert.equal(after("a|b", put(null, "c.png"), tableRules), "a![](notebook://c.png)|b");
  assert.equal(after("|/im|\nb", put(null, "c.png"), tableRules), "![](notebook://c.png)|\nb");
  assert.equal(after("a|b", put(0, "c.png"), tableRules), "![](notebook://c.png)|ab");
  assert.equal(after("a|b", put(9, "c.png"), tableRules), "ab![](notebook://c.png)|");
  assert.equal(insertImages(note("|", tableRules), ["a.png"], null).userEvent, "input.paste");
});

test("an image goes in a cell, or under a table it is dropped on", () => {
  const table = "| a | b |\n| - | - |\n| c | d |";
  /** What the note becomes with the caret at `caret`. */
  const put = (caret, at, inserted = table) => {
    const empty = note("|", tableRules);
    const { state } = empty.update({
      changes: { from: 0, insert: `x\n\n${inserted}\n` },
      selection: { anchor: caret },
      filter: false,
    });
    return state.update(insertImages(state, ["e.png"], at)).state.sliceDoc();
  };
  const image = "![](notebook://e.png)";
  assert.equal(put(6, null), `x\n\n${table.replace("a", `a${image}`)}\n`);
  assert.equal(put(0, 10), `x\n\n${table}\n\n${image}\n`);
  assert.equal(put(6, 10), put(0, 10), "with a cell open");
  const bare = "a | b\n- | -\nc | d";
  assert.equal(put(3, null, bare), `x\n\n${image}${bare}\n`, "in a cell with no mark before it");
  const end = 3 + bare.length;
  assert.equal(put(end, null, bare), `x\n\n${bare}${image}\n`, "in the last one");
  const below = 3 + table.length + 1;
  assert.equal(put(below, null), `x\n\n${table}\n\n${image}`, "in the line under it");
  assert.equal(put(6, 0), `${image}x\n\n${table}\n`);
});

test("what is dropped goes to its place, or under the table there", () => {
  const insert = "x\n\n| a |\n| - |\n\ny";
  const { state } = note("|", tableRules).update({ changes: { from: 0, insert }, filter: false });
  assert.deepEqual(dropPlace(state, 1), { pos: 1, table: null });
  assert.deepEqual(dropPlace(state, 99), { pos: 17, table: null });
  const { pos, table } = dropPlace(state, 5);
  assert.deepEqual([pos, table.from, table.to], [14, 3, 14]);
});

test("an image brought in gets its new address, while it is there", () => {
  const change = (at, address) => (state) => replaceAddress(state, at, address, "z.png");
  const text = '|x ![a](b.png "T") ![c](<d e.png>)';
  const first = '|x ![a](notebook://z.png "T") ![c](<d e.png>)';
  assert.equal(after(text, change(2, "b.png")), first);
  assert.equal(after(text, change(17, "b.png")), first);
  assert.equal(after(text, change(18, "d e.png")), '|x ![a](b.png "T") ![c](notebook://z.png)');
  assert.equal(after(text, change(99, "d e.png")) !== null, true);
  assert.equal(after(text, change(2, "c.png")), null);
  assert.equal(after(text, change(0, "b.png")), null);
  assert.equal(after("|![a][b]", change(0, "b")), null);
  assert.equal(replaceAddress(note(text), 2, "b.png", "z.png").userEvent, "input");
});
