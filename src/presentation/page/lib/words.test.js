import assert from "node:assert/strict";
import { test } from "node:test";
import { wordsIn } from "./words.js";

test("words are counted as they are read", () => {
  const cases = {
    "": 0,
    " \n - ": 0,
    "um dois\ntrês": 3,
    "guarda-chuva d'água d’água 3,5 1.000": 5,
    "ac\u0327a\u0303o": 1,
    "um—dois, três.": 3,
    "um - dois": 2,
    "# Título": 1,
    "**ne**grito *itálico* <u>sub</u>": 3,
    "veja [este site](https://a.b/c-d) agora": 4,
    "[a](b\nc) d": 4,
    "a < b\nc > d": 4,
    "- [x] feito": 2,
    "1. um\n2) dois\n  10. três\n> 3. quatro": 4,
    "em 1990. Depois": 3,
    "1.a": 1,
    "```js\num dois\n```\ntrês": 3,
    "> ~~~ a b\n> um\n> ~~~": 1,
    "- ```sh\n  um\n  ```\n1. ```x y\n   ```": 1,
    "10. ```js\n    um\n    ```": 1,
    "-  ```js\n   um\n   ```": 1,
    "```um``` dois": 2,
    "``` um ` dois": 2,
    "`um dois` a``": 3,
    "a ```b": 2,
    "~~ a": 1,
    "| a | b |\n|---|---|\n| 1 | dois |": 4,
  };
  for (const [text, count] of Object.entries(cases)) {
    assert.equal(wordsIn(text), count, JSON.stringify(text));
  }
});
