import assert from "node:assert/strict";
import { test } from "node:test";
import { closeQuestion } from "./closing.js";

const t = (key, values) => (values ? `${key} ${values.name}` : key);

test("one note is named in the text", () => {
  assert.deepEqual(closeQuestion(t, ["Garden"]), {
    text: "close.text_one Garden",
    list: [],
    save: "close.save_one",
    discard: "close.discard_one",
  });
});

test("several notes are listed", () => {
  assert.deepEqual(closeQuestion(t, ["Garden", "Bread"]), {
    text: "close.text",
    list: ["Garden", "Bread"],
    save: "close.save",
    discard: "close.discard",
  });
});
