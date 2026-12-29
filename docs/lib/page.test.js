// Checks that hold the website (FR-64 to FR-67) to the app it presents, so that
// neither drifts from the other unnoticed. Adapted from csview's.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { LANGUAGES, THEMES } from "./site.js";
import { wordsIn } from "./writing.js";

const ROOT = new URL("../../", import.meta.url);
const APP = "src/presentation/page/";
const ADDRESS = "https://marcos-venicius.github.io/notebook/";
const REPOSITORY = "https://github.com/marcos-venicius/notebook";

const bytes = (path) => readFileSync(new URL(path, ROOT));
const read = (path) => bytes(path).toString("utf8");
const all = (text, pattern) => [...text.matchAll(pattern)];

const page = read("docs/index.html");
const policy = read("docs/privacy.html");
/** What the privacy policy leads to, besides the project's own. */
const POLICIES = [
  "https://developers.google.com/terms/api-services-user-data-policy",
  "https://myaccount.google.com/connections",
  "https://docs.github.com/site-policy/privacy-policies/github-privacy-statement",
];
const version = read("Cargo.toml").match(/^version = "([^"]+)"/m)[1];

/** Text as the browser shows it: entities read, white space collapsed. */
const shown = (text) =>
  text
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&amp;", "&")
    .trim()
    .replace(/\s+/g, " ");

/** The English of the pages for each key; one used twice must hold the same text. */
function pageTexts() {
  const texts = {};
  const keep = (key, text) => {
    assert.ok(!(key in texts) || texts[key] === shown(text), `${key} differs`);
    texts[key] = shown(text);
  };
  for (const [, key, text] of all(
    page + policy,
    /<\w+[^>]*?\sdata-i18n="([^"]+)"[^>]*>([^<]*)</g,
  )) {
    keep(key, text);
  }
  for (const [marker, attribute] of [
    ["data-i18n-label", "aria-label"],
    ["data-i18n-alt", "alt"],
  ]) {
    for (const [tag, key] of all(
      page + policy,
      new RegExp(`<[^>]*\\s${marker}="([^"]+)"[^>]*>`, "g"),
    )) {
      keep(key, tag.match(new RegExp(`\\s${attribute}="([^"]*)"`))[1]);
    }
  }
  return texts;
}

const translations = (language) => JSON.parse(read(`docs/i18n/${language}.json`));

test("the site is translated whole", () => {
  const texts = pageTexts();
  assert.ok(Object.keys(texts).length > 90, "the page's texts were not found");
  assert.deepEqual(translations("en-US"), texts);
  for (const language of LANGUAGES) {
    const translated = translations(language);
    assert.deepEqual(Object.keys(translated).sort(), Object.keys(texts).sort(), language);
    const empty = Object.keys(translated).filter((key) => translated[key].trim() === "");
    assert.deepEqual(empty, [], language);
  }
});

test("the site names the version being built, and one size", () => {
  assert.ok(page.includes(`<b>v${version}</b>`));
  const data = JSON.parse(
    page.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/)[1],
  );
  assert.equal(data["@type"], "SoftwareApplication");
  assert.equal(data.name, "Notebook");
  assert.equal(data.url, ADDRESS);
  assert.equal(data.softwareVersion, version);
  assert.ok(page.includes(`<b>${data.fileSize}</b>`));
  assert.ok(page.includes(`>${data.fileSize}</strong>`));
});

test("every key the site shows is one of the app's shortcuts", () => {
  const known = JSON.parse(read(`${APP}shortcuts.json`)).flatMap(({ keys }) => keys);
  const keys = all(page, /<kbd data-keys>([^<]+)<\/kbd>/g).map(([, name]) => name);
  assert.ok(keys.length >= 10, "the site's shortcuts were not found");
  assert.deepEqual(
    keys.filter((name) => !known.includes(name)),
    [],
  );
});

test("the site has the app's palettes, themes, fonts and icon", () => {
  const app = read(`${APP}style.css`);
  const from = app.indexOf(":root {\n  --bg");
  const chosen = app.indexOf(':root[data-theme="sereno-dark"] {', from);
  const palettes = app.slice(from, app.indexOf("\n}\n", chosen) + 3);
  assert.ok(from > 0 && chosen > from && palettes.split("\n").length > 50);
  assert.ok(read("docs/style.css").includes(palettes), "the palettes differ");

  const offered = all(page, /role="menuitemradio" value="([^"]+)"/g).map(([, name]) => name);
  assert.deepEqual(offered, THEMES);

  for (const [, font] of all(read("docs/style.css"), /url\("fonts\/([^"]+)"\)/g)) {
    assert.ok(bytes(`docs/fonts/${font}`).equals(bytes(`${APP}fonts/${font}`)), font);
  }
  assert.ok(bytes("docs/notebook.svg").equals(bytes("assets/notebook.svg")));
});

test("the note at the top has as many words as it says", () => {
  const demo = page.slice(page.indexOf('id="demo"'), page.indexOf('class="w-status"'));
  const keys = all(
    demo.replace(/<div class="w-blocks"[\s\S]*?<\/div>/, ""),
    /data-i18n="([^"]+)"/g,
  );
  for (const language of LANGUAGES) {
    const texts = translations(language);
    const count = wordsIn(keys.map(([, key]) => texts[key]).join(" "));
    assert.equal(Number.parseInt(texts["showcase.words"], 10), count, language);
  }
});

test("nothing on the site is fetched from elsewhere", () => {
  const outside =
    /src="(https?:)?\/\/|<link(?![^>]*rel="canonical")[^>]*href="(https?:)?\/\/|url\(\s*["']?(https?:)?\/\/|(fetch|import)\(\s*["'`]https?:|from "https?:/;
  for (const file of [
    "index.html",
    "privacy.html",
    "style.css",
    "dom/site.js",
    "dom/demo.js",
    "lib/site.js",
    "lib/writing.js",
  ]) {
    assert.doesNotMatch(read(`docs/${file}`), outside, file);
  }
});

test("the site names only its own address and the repository", () => {
  for (const file of ["index.html", "privacy.html", "robots.txt", "sitemap.xml"]) {
    const text = read(`docs/${file}`);
    const foreign = all(text, /https?:\/\/[^"\s<]+/g)
      .map(([address]) => address)
      .filter(
        (address) =>
          !address.startsWith(ADDRESS) &&
          !(file === "privacy.html" && POLICIES.includes(address)) &&
          ![REPOSITORY, "https://schema.org"].includes(address) &&
          !address.startsWith(`${REPOSITORY}/releases/latest/download/`) &&
          !address.startsWith("http://www.sitemaps.org/schemas/"),
      );
    assert.deepEqual(foreign, [], file);
    assert.ok(text.includes(ADDRESS), file);
  }
  for (const tag of [
    `<link rel="canonical" href="${ADDRESS}" />`,
    `<meta property="og:url" content="${ADDRESS}" />`,
    `<meta property="og:image" content="${ADDRESS}og.png" />`,
    `<meta name="twitter:image" content="${ADDRESS}og.png" />`,
    '<meta name="twitter:card" content="summary_large_image" />',
    '<meta property="og:image:width" content="1200" />',
    '<meta property="og:image:height" content="630" />',
  ]) {
    assert.ok(page.includes(tag), tag);
  }
  assert.ok(read("docs/robots.txt").includes(`Sitemap: ${ADDRESS}sitemap.xml`));
  for (const address of [ADDRESS, `${ADDRESS}privacy.html`]) {
    assert.ok(read("docs/sitemap.xml").includes(`<loc>${address}</loc>`));
  }
  assert.ok(policy.includes(`<link rel="canonical" href="${ADDRESS}privacy.html" />`));
  assert.ok(page.includes('href="privacy.html"'));
});

test("the site's pictures are there, as large as it says", () => {
  const size = (path) => {
    const png = bytes(path);
    assert.equal(png.toString("latin1", 12, 16), "IHDR", path);
    return [png.readUInt32BE(16), png.readUInt32BE(20)];
  };
  assert.deepEqual(size("docs/og.png"), [1200, 630]);
  const shots = all(page, /<img src="(shots\/[^"]+)" width="(\d+)" height="(\d+)"/g);
  assert.equal(shots.length, 4);
  for (const [, path, width, height] of shots) {
    assert.deepEqual(size(`docs/${path}`), [width * 2, height * 2], path);
  }
});
