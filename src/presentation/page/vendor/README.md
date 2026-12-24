# Bundled CodeMirror

The editor's library (NFR-08), compiled into the `notebook` binary and served over
`notebook://` as `/vendor/codemirror.js`, so that building Notebook needs no npm.

| What     | Value                                                                      |
| -------- | -------------------------------------------------------------------------- |
| Upstream | <https://codemirror.net>, <https://lezer.codemirror.net>                   |
| License  | MIT for every package, with each one's copyright: `codemirror-LICENSE.txt` |

The packages, pinned: `@codemirror/commands` 6.11.2, `@codemirror/lang-markdown` 6.5.3,
`@codemirror/language` 6.13.1, `@codemirror/state` 6.7.6, `@codemirror/view` 6.44.4,
`@lezer/common` 1.5.7, `@lezer/highlight` 1.2.5, `@lezer/lr` 1.4.14, `@lezer/markdown` 1.8.3,
`@marijn/find-cluster-break` 1.0.4, `crelt` 1.0.7, `style-mod` 4.1.5 and `w3c-keyname` 2.2.8, with
what `@codemirror/lang-markdown` asks for besides: `@codemirror/autocomplete` 6.20.4,
`@codemirror/lang-css` 6.3.1, `@codemirror/lang-html` 6.4.12, `@codemirror/lang-javascript` 6.2.5,
`@codemirror/lint` 6.9.8, `@lezer/css` 1.3.9, `@lezer/html` 1.3.14 and `@lezer/javascript` 1.5.8.

More than half of the file is the languages that color a block of code (FR-62). Besides those
above: `@codemirror/lang-cpp` 6.0.3, `@codemirror/lang-go` 6.0.1, `@codemirror/lang-json` 6.0.2,
`@codemirror/lang-python` 6.2.1, `@codemirror/lang-rust` 6.0.2, `@codemirror/lang-sql` 6.10.0,
`@codemirror/lang-yaml` 6.1.4 and `@codemirror/legacy-modes` 6.5.5 (shell and TOML), with
`@lezer/cpp` 1.1.6, `@lezer/go` 1.0.3, `@lezer/json` 1.0.3, `@lezer/python` 1.1.22,
`@lezer/rust` 1.0.3 and `@lezer/yaml` 1.1.0.

To make the file again, or to move to other versions, in an empty folder outside the repository:

```sh
npm init -y
npm install --save-exact esbuild@0.28.2 @codemirror/{commands@6.11.2,lang-markdown@6.5.3} \
  @codemirror/{language@6.13.1,state@6.7.6,view@6.44.4,autocomplete@6.20.4,lint@6.9.8} \
  @codemirror/{lang-css@6.3.1,lang-html@6.4.12,lang-javascript@6.2.5} \
  @lezer/{common@1.5.7,highlight@1.2.5,lr@1.4.14,markdown@1.8.3} \
  @codemirror/{lang-cpp@6.0.3,lang-go@6.0.1,lang-json@6.0.2,lang-python@6.2.1} \
  @codemirror/{lang-rust@6.0.2,lang-sql@6.10.0,lang-yaml@6.1.4,legacy-modes@6.5.5} \
  @lezer/{css@1.3.9,html@1.3.14,javascript@1.5.8,cpp@1.1.6,go@1.0.3} \
  @lezer/{json@1.0.3,python@1.1.22,rust@1.0.3,yaml@1.1.0} \
  @marijn/find-cluster-break@1.0.4 crelt@1.0.7 style-mod@4.1.5 w3c-keyname@2.2.8
cat > entry.js <<'END'
export { history, redo, standardKeymap, undo } from "@codemirror/commands";
export { cppLanguage } from "@codemirror/lang-cpp";
export { cssLanguage } from "@codemirror/lang-css";
export { goLanguage } from "@codemirror/lang-go";
export { htmlLanguage } from "@codemirror/lang-html";
export { jsxLanguage, tsxLanguage, typescriptLanguage } from "@codemirror/lang-javascript";
export { jsonLanguage } from "@codemirror/lang-json";
export {
  commonmarkLanguage,
  deleteMarkupBackward,
  insertNewlineContinueMarkupCommand,
} from "@codemirror/lang-markdown";
export { pythonLanguage } from "@codemirror/lang-python";
export { rustLanguage } from "@codemirror/lang-rust";
export { StandardSQL } from "@codemirror/lang-sql";
export { yamlLanguage } from "@codemirror/lang-yaml";
export { ensureSyntaxTree, Language, StreamLanguage, syntaxTree } from "@codemirror/language";
export { shell } from "@codemirror/legacy-modes/mode/shell";
export { toml } from "@codemirror/legacy-modes/mode/toml";
export {
  EditorSelection,
  EditorState,
  findClusterBreak,
  Prec,
  StateEffect,
  StateField,
} from "@codemirror/state";
export {
  Decoration,
  drawSelection,
  EditorView,
  keymap,
  layer,
  RectangleMarker,
  ViewPlugin,
  WidgetType,
} from "@codemirror/view";
export { highlightTree, tagHighlighter, tags } from "@lezer/highlight";
export { parseCode, Table, TaskList } from "@lezer/markdown";
END
npx esbuild entry.js --bundle --minify --format=esm --charset=utf8 --legal-comments=none \
  --outfile=codemirror.js
```

Two things let it run under the page's Content Security Policy unchanged (NFR-06), and a test in
`tests/page.rs` checks both: it has no `eval` and no `new Function`, and it fetches nothing.
