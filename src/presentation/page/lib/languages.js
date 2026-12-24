// The languages code is colored in (FR-62), and what each part of it looks like.

import {
  cppLanguage,
  cssLanguage,
  goLanguage,
  htmlLanguage,
  jsonLanguage,
  jsxLanguage,
  pythonLanguage,
  rustLanguage,
  StandardSQL,
  StreamLanguage,
  shell,
  tagHighlighter,
  tags,
  toml,
  tsxLanguage,
  typescriptLanguage,
  yamlLanguage,
} from "../vendor/codemirror.js";

/** Each language, with the names a block may give it. */
const LANGUAGES = [
  [StreamLanguage.define(shell), "sh bash zsh shell console"],
  [jsonLanguage, "json jsonc"],
  [jsxLanguage, "js jsx mjs cjs javascript"],
  [typescriptLanguage, "ts mts cts typescript"],
  [tsxLanguage, "tsx"],
  [htmlLanguage, "html htm"],
  [cssLanguage, "css"],
  [pythonLanguage, "py python"],
  [rustLanguage, "rs rust"],
  [goLanguage, "go golang"],
  [StandardSQL.language, "sql"],
  [yamlLanguage, "yaml yml"],
  [StreamLanguage.define(toml), "toml"],
  // C is read as C++, which has nearly all of it.
  [cppLanguage, "c h cpp c++ cc cxx hpp"],
];

const PARSERS = new Map(
  LANGUAGES.flatMap(([language, names]) => names.split(" ").map((name) => [name, language.parser])),
);

/** The name of the language in `info`, what follows the mark that opens a block. */
export const nameIn = (info) => info.trim().split(/\s/)[0];

/** The parser of the language in `info`, or null when it has no colors here. */
export const parserOf = (info) => PARSERS.get(nameIn(info).toLowerCase()) ?? null;

const { definition, function: called, special, standard } = tags;

/** The style of each part of the code; what is in none is plain. */
export const HIGHLIGHTER = tagHighlighter([
  { tag: tags.comment, class: "code-comment" },
  {
    tag: [
      tags.keyword,
      tags.atom,
      tags.bool,
      tags.null,
      tags.self,
      tags.typeName,
      tags.tagName,
      tags.attributeName,
      tags.macroName,
      tags.escape,
      tags.meta,
    ],
    class: "code-keyword",
  },
  // A kind of keyword to the library, but part of a number.
  { tag: tags.unit, class: "code-plain" },
  { tag: [tags.string, tags.regexp, tags.character], class: "code-string" },
  {
    tag: [
      tags.propertyName,
      tags.className,
      called(tags.variableName),
      called(definition(tags.variableName)),
      standard(tags.variableName),
      special(tags.propertyName),
    ],
    class: "code-function",
  },
]);
