import assert from "node:assert/strict";
import { test } from "node:test";
import { find, ranked } from "./search.js";

const found = (name, query) => {
  const match = find(name, query);
  return match && name.slice(match.from, match.to);
};

test("case and accents are ignored", () => {
  assert.equal(found("Pão de fermentação", "PAO"), "Pão");
  assert.equal(found("Pao", "pão"), "Pao");
  assert.equal(found("Fermentação", "acao"), "ação");
  assert.equal(found("a", "b"), null);
  assert.equal(found("Maß", "s"), null);
});

test("the stretch found is of the name as written", () => {
  // Accents apart from their letters, and letters of two units.
  assert.deepEqual(find("Pa\u0303o doce", "o d"), { from: 3, to: 6 });
  assert.deepEqual(find("👩 casa", "casa"), { from: 3, to: 7 });
  assert.deepEqual(find("İx", "x"), { from: 1, to: 2 });
});

test("the spaces around what is typed do not count", () => {
  assert.equal(found("a b", " a "), "a");
  assert.deepEqual(find("a b", " "), { from: 0, to: 0 });
});

const compare = (a, b) => (a < b ? -1 : Number(a > b));

test("names that start with it come first, then words that do", () => {
  const notes = [
    "Cachorro",
    "Melhorias",
    "Ahora",
    "4horas",
    "Bom (hora)",
    "A hora",
    "Horta",
    "Horário",
    "Nada",
  ];
  const list = ranked(
    notes.map((name) => ({ name, path: name })),
    "hor",
    compare,
  );
  assert.deepEqual(
    list.map(({ name }) => name),
    ["Horta", "Horário", "A hora", "Bom (hora)", "4horas", "Ahora", "Cachorro", "Melhorias"],
  );
  assert.deepEqual(list[2].match, { from: 2, to: 5 });
});

test("notes with the same name go by where they are", () => {
  const notes = [
    { name: "a", path: "z/a.md" },
    { name: "a", path: "b/a.md" },
  ];
  const paths = ranked(notes, "", compare).map(({ path }) => path);
  assert.deepEqual(paths, ["b/a.md", "z/a.md"]);
});
