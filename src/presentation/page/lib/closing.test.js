import assert from "node:assert/strict";
import { test } from "node:test";
import { closeQuestion } from "./closing.js";

const t = (key, values) => (values ? `${key} ${values.name}` : key);

test("one note is named in the text", () => {
  assert.deepEqual(closeQuestion(t, ["Garden"], false), {
    title: "close.title",
    text: "close.text_one Garden",
    list: [],
    save: "close.save_one",
    discard: "close.discard_one",
  });
});

test("several notes are listed", () => {
  assert.deepEqual(closeQuestion(t, ["Garden", "Bread"], false), {
    title: "close.title",
    text: "close.text",
    list: ["Garden", "Bread"],
    save: "close.save",
    discard: "close.discard",
  });
});

test("an export has a question of its own", () => {
  const question = {
    title: "close.export_title",
    save: "close.save_export",
    discard: "close.discard_export",
  };
  assert.deepEqual(closeQuestion(t, ["Garden"], true), {
    ...question,
    text: "close.text_one Garden",
    list: [],
  });
  assert.deepEqual(closeQuestion(t, ["Garden", "Bread"], true), {
    ...question,
    text: "close.text",
    list: ["Garden", "Bread"],
  });
});
