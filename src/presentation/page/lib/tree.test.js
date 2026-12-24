import assert from "node:assert/strict";
import { test } from "node:test";
import {
  contentsOf,
  firstOf,
  homeFor,
  isWithin,
  leadingTo,
  markOf,
  moved,
  parentOf,
  rowsOf,
  step,
  stretchOf,
  targetOf,
} from "./tree.js";

const { compare } = new Intl.Collator("pt-BR", { numeric: true });

/** Entries from paths, a folder's ending with a `/`, and with `+` when it holds others. */
const entries = (...paths) =>
  paths.map((text) => {
    const path = text.replace(/\/?\+?$/, "");
    const name = path.split("/").at(-1).replace(/\.md$/, "");
    return { path, name, folder: /\/\+?$/.test(text), others: text.endsWith("+") };
  });

const HOME = entries(
  "Leituras.md",
  "Casa/",
  "Casa/Horta.md",
  "Casa/Conserto.md",
  "Estudos/",
  "Estudos/Verbos.md",
  "Receitas/",
  "Receitas/Pão.md",
  "Receitas/Doces/",
  "Receitas/Doces/Bolo.md",
);

const view = (options = {}) => ({
  open: new Set(),
  query: "",
  flipped: new Set(),
  compare,
  ...options,
});

/** The rows as text: indented, `-` on an open folder, `+` on a closed one, `~` when dimmed. */
const drawn = (list, options) =>
  rowsOf(list, view(options)).map(({ name, folder, open, depth, dim }) => {
    const sign = folder ? (open ? "-" : "+") : "";
    return `${" ".repeat(depth)}${sign}${name}${dim ? "~" : ""}`;
  });

test("folders come first, then notes, each by name", () => {
  assert.deepEqual(drawn(HOME), ["+Casa", "+Estudos", "+Receitas", "Leituras"]);
  assert.deepEqual(drawn(entries("b10.md", "Á.md", "b2.md", "a.md", "z/", "C.md")), [
    "+z",
    "a",
    "Á",
    "b2",
    "b10",
    "C",
  ]);
});

test("an open folder shows what is in it", () => {
  assert.deepEqual(drawn(HOME, { open: new Set(["Receitas", "Receitas/Doces"]) }), [
    "+Casa",
    "+Estudos",
    "-Receitas",
    " -Doces",
    "  Bolo",
    " Pão",
    "Leituras",
  ]);
  const inside = { open: new Set(["Receitas/Doces"]) };
  assert.deepEqual(drawn(HOME, inside), drawn(HOME), "the one it is in is closed");
});

test("an open folder may have nothing in it", () => {
  const rows = rowsOf(entries("Vazia/"), view({ open: new Set(["Vazia"]) }));
  assert.deepEqual(
    rows.map(({ path, open }) => [path, open]),
    [["Vazia", true]],
  );
});

test("with no search, nothing is marked as found", () => {
  assert.ok(rowsOf(HOME, view({ query: " " })).every(({ match }) => match === null));
});

test("a search keeps what matches and what leads to it", () => {
  assert.deepEqual(drawn(HOME, { query: "do", open: new Set(["Casa"]) }), [
    "+Estudos",
    "-Receitas~",
    " +Doces",
  ]);
  const [estudos, receitas] = rowsOf(HOME, view({ query: "do" }));
  assert.deepEqual(estudos.match, { from: 4, to: 6 });
  assert.equal(receitas.match, null);
  assert.deepEqual(drawn(HOME, { query: "xyz" }), []);
  assert.deepEqual(drawn(HOME, { query: "  " }), drawn(HOME));
});

test("a folder opened during a search shows all it has", () => {
  assert.deepEqual(drawn(HOME, { query: "do", flipped: new Set(["Estudos", "Receitas"]) }), [
    "-Estudos",
    " Verbos~",
    "+Receitas~",
  ]);
});

test("a folder that matches and leads to matches shows only those", () => {
  const list = entries("ab/", "ab/ab.md", "ab/c.md");
  assert.deepEqual(drawn(list, { query: "ab" }), ["-ab", " ab"]);
});

test("unsaved notes have a dot, and closed folders with one a ring", () => {
  const marks = (open, ...modified) =>
    rowsOf(HOME, view({ open: new Set(open) }))
      .map((row) => [row.name, markOf(row, new Set(modified))])
      .filter(([, mark]) => mark);
  assert.deepEqual(marks([], "Leituras.md", "Receitas/Doces/Bolo.md"), [
    ["Receitas", "ring"],
    ["Leituras", "dot"],
  ]);
  assert.deepEqual(marks(["Receitas"], "Receitas/Doces/Bolo.md"), [["Doces", "ring"]]);
  assert.deepEqual(marks([]), []);
});

test("paths", () => {
  assert.equal(parentOf("a/b/c.md"), "a/b");
  assert.equal(parentOf("c.md"), "");
  assert.deepEqual(leadingTo("a/b/c.md"), ["a", "a/b"]);
  assert.deepEqual(leadingTo("c.md"), []);
  assert.ok(isWithin("a/b", "a") && isWithin("a", "a") && isWithin("a", ""));
  assert.ok(!isWithin("ab", "a") && !isWithin("a", "a/b"));
  assert.equal(moved("a/b/c.md", "a", "x/a"), "x/a/b/c.md");
  assert.equal(moved("a", "a", "z"), "z");
  assert.equal(moved("ab", "a", "z"), "ab");
  assert.equal(moved("ab", "", "z"), "ab");
});

test("moving through the rows stops at either end", () => {
  const rows = rowsOf(HOME, view());
  assert.equal(step(rows, "Casa", 1), "Estudos");
  assert.equal(step(rows, "Estudos", -1), "Casa");
  assert.equal(step(rows, "Casa", -1), "Casa");
  assert.equal(step(rows, "Leituras.md", 1), "Leituras.md");
  assert.equal(step(rows, "gone", 1), "Casa");
  assert.equal(step(rows, "gone", -1), "Casa");
  assert.equal(step([], "Casa", 1), null);
});

test("the first result is one that matches", () => {
  assert.equal(firstOf(rowsOf(HOME, view({ query: "bolo" }))), "Receitas/Doces/Bolo.md");
  assert.equal(firstOf(rowsOf(HOME, view())), "Casa");
  assert.equal(firstOf([]), null);
});

test("where a drag goes", () => {
  // Casa, Estudos, Receitas, Doces, Pão, Leituras
  const rows = rowsOf(HOME, view({ open: new Set(["Receitas"]) }));
  const over = (dragged) => [0, 1, 2, 3, 4, 5, 6, -1].map((at) => targetOf(rows, dragged, at));
  assert.deepEqual(over("Leituras.md"), [
    "Casa",
    "Estudos",
    "Receitas",
    "Receitas/Doces",
    "Receitas",
    "",
    "",
    "",
  ]);
  assert.deepEqual(over("Receitas"), ["Casa", "Estudos", "", null, null, "", "", ""]);
  assert.equal(targetOf(rows, "Receitas/Doces", 3), "Receitas", "over its own place");
});

test("the rows of a folder", () => {
  const rows = rowsOf(HOME, view({ open: new Set(["Receitas"]) }));
  assert.deepEqual(stretchOf(rows, "Receitas"), { from: 2, count: 3 });
  assert.deepEqual(stretchOf(rows, "Casa"), { from: 0, count: 1 });
  assert.deepEqual(stretchOf(rows, ""), { from: 0, count: 6 });
});

test("what goes with a folder", () => {
  const list = entries("a/", "a/b.md", "a/c/+", "a/c/d.md", "ab.md", "e/");
  assert.deepEqual(contentsOf(list, "a"), { notes: 2, others: true });
  assert.deepEqual(contentsOf(list, "e"), { notes: 0, others: false });
});

test("something new goes in the selected folder, or beside the selected note", () => {
  assert.equal(homeFor({ path: "a/b", folder: true }), "a/b");
  assert.equal(homeFor({ path: "a/b.md", folder: false }), "a");
  assert.equal(homeFor({ path: "b.md", folder: false }), "");
  assert.equal(homeFor(null), "");
});
