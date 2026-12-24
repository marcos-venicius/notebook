import assert from "node:assert/strict";
import { test } from "node:test";
import { deleteQuestion, takenQuestion } from "./questions.js";

const t = (key, values) => (values ? `${key} ${JSON.stringify(values)}` : key);

test("deleting a note", () => {
  const nothing = { notes: 1, others: true };
  assert.deepEqual(deleteQuestion(t, { name: "a", folder: false }, nothing), {
    title: 'delete.title {"name":"a"}',
    text: "delete.note",
    buttons: [
      { label: "delete.cancel", action: null, primary: false },
      { label: "delete.delete", action: "delete", primary: true },
    ],
  });
});

test("deleting a folder says what goes with it", () => {
  const text = (notes, others) =>
    deleteQuestion(t, { name: "a", folder: true }, { notes, others }).text;
  assert.equal(text(0, false), "delete.folder");
  assert.equal(text(1, false), "delete.folder_one");
  assert.equal(text(2, false), 'delete.folder_many {"count":2}');
  assert.equal(text(1, true), "delete.folder_one delete.others");
});

test("a note that is taken can be replaced", () => {
  const taken = { name: "a", folder: false, place: "Casa", moving: true };
  assert.deepEqual(takenQuestion(t, taken), {
    title: 'taken.note {"name":"a","place":"Casa"}',
    text: "taken.replace_text",
    buttons: [
      { label: "taken.replace", action: "replace", primary: false },
      { label: "taken.cancel", action: null, primary: true },
    ],
  });
});

test("a folder that is taken is only told of", () => {
  const taken = { name: "a", folder: true, place: "Casa" };
  assert.deepEqual(takenQuestion(t, { ...taken, moving: true }), {
    title: 'taken.folder {"name":"a","place":"Casa"}',
    text: "taken.move_folder",
    buttons: [{ label: "taken.ok", action: null, primary: true }],
  });
  assert.equal(takenQuestion(t, { ...taken, moving: false }).text, "taken.rename_folder");
});
