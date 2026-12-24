import assert from "node:assert/strict";
import { test } from "node:test";

import { highlightTree } from "../vendor/codemirror.js";
import { HIGHLIGHTER, nameIn, parserOf } from "./languages.js";

test("the language of a block is the first word after its mark", () => {
  assert.equal(nameIn(" JS title=a"), "JS");
  assert.equal(nameIn("c++"), "c++");
  assert.equal(nameIn(""), "");
  assert.equal(parserOf("js"), parserOf("JSX\tx"));
  assert.equal(parserOf(""), null);
  assert.equal(parserOf("brainfuck"), null);
});

const SHORT = { comment: "c", keyword: "k", string: "s", function: "f" };

/** `text` with each colored part as `[c what]`, by the first letter of its style. */
function colored(info, text) {
  let out = "";
  let at = 0;
  highlightTree(parserOf(info).parse(text), HIGHLIGHTER, (from, to, name) => {
    const short = SHORT[name.replace("code-", "")];
    const part = text.slice(from, to);
    out += text.slice(at, from) + (short ? `[${short} ${part}]` : part);
    at = to;
  });
  return out + text.slice(at);
}

test("each language has its colors, under each of its names", () => {
  const cases = [
    ["sh bash zsh shell console", 'if rm "a"; then # b', '[k if] [f rm] [s "a"]; [k then] [c # b]'],
    ["json jsonc", '{"a": [1, true, null, "b"]}', '{[f "a"]: [1, [k true], [k null], [s "b"]]}'],
    ["js jsx mjs cjs javascript", "f(<b c='d'/>, /e/)", "[f f](<[k b] [k c]=[s 'd']/>, [s /e/])"],
    ["ts mts cts typescript", "let a: string = this.b", "[k let] a: [k string] = [k this].[f b]"],
    ["tsx", "let a: B = <b/>", "[k let] a: [k B] = <[k b]/>"],
    ["html htm", "<!-- a --><p b='c'>&lt;", "[c <!-- a -->]<[k p] [k b]=[s 'c']>[s &lt;]"],
    ["css", ".a { width: 1px; /* b */ }", ".[f a] { [f width]: 1px; [c /* b */] }"],
    ["py python", "def a(b): return None", "[k def] [f a](b): [k return] [k None]"],
    ["rs rust", 'fn a() { b!("c\\n") }', '[k fn] [f a]() { [k b!]([s "c]\\n[s "]) }'],
    ["go golang", "func a() { return nil }", "[k func] [f a]() { [k return] [k nil] }"],
    ["sql", "SELECT a -- b", "[k SELECT] a [c -- b]"],
    ["yaml yml", "a: 'b' # c", "[f a]: [s 'b'] [c # c]"],
    ["toml", 'a = "b" # c', '[f a] = [s "b"] [c # c]'],
    [
      "c h cpp c++ cc cxx hpp",
      "#include <a>\nint b() {}",
      "[k #include] [s <a>]\n[k int] [f b]() {}",
    ],
  ];
  for (const [names, text, wanted] of cases) {
    for (const name of names.split(" ")) {
      assert.equal(colored(name, text).replaceAll("][k !]", "!]"), wanted, name);
    }
  }
});

test("each part of the code has its color", () => {
  const cases = [
    ["py", "self.a = len(b)", "self.[f a] = [f len](b)"],
    ["js", "function a() { b.c() }", "[k function] [f a]() { b.[f c]() }"],
    ["js", "a = 'b\\n'", "a = [s 'b][k \\n][s ']"],
    ["css", "a { color: red }", "[k a] { [f color]: [k red] }"],
    ["go", "a := 'b'", "a := [s 'b']"],
    ["rs", "#[a]\nstruct B;", "[k #[a]]\n[k struct] [k B];"],
  ];
  for (const [name, text, wanted] of cases) {
    assert.equal(colored(name, text), wanted);
  }
});
