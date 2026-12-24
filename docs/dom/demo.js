// The note at the top of the site, which writes itself (FR-65). The page has it
// whole; this types it again, once, when it comes into view. ../lib/writing.js
// says what shows at each key. With motion turned down, the note is just there.

import { sourceOf, typed, waitAfter, wordsIn } from "../lib/writing.js";

const LINE_PAUSE = 320;
const MENU_PAUSE = 900;
const CELL_PAUSE = 130;
/** What is typed for the table, as the menu of blocks says. */
const TABLE = "/table";

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const note = document.getElementById("demo");
const table = note.querySelector("table");
const menu = note.querySelector(".w-blocks");
const words = document.getElementById("demo-words");
const oneWord = document.getElementById("demo-word");
const skip = document.getElementById("demo-skip");
const again = document.getElementById("demo-again");
const holder = note.querySelector(".w-table");

// The page's own nodes, which are put back at the end and are never changed
// here, so that changing the language still finds them.
const lines = [...note.querySelectorAll(".w-line")].map((node) => ({
  node,
  lead: node.dataset.lead ?? "",
  children: [...node.childNodes],
}));
const cells = [...table.querySelectorAll("th, td")].map((node) => ({
  node,
  lead: "",
  children: [...node.childNodes],
}));

/** Rises with each start and stop, so that an older run knows to give up. */
let run = 0;
let hasBeenSeen = false;

const caret = document.createElement("span");
caret.className = "w-caret";

/** `line` as it would be typed, in the language it is in now. */
const read = ({ lead, children }) => ({
  lead,
  pieces: children.map((child) => ({
    open: child.dataset?.open ?? "",
    text: child.nodeType === Node.TEXT_NODE ? child.data.replace(/\s+/g, " ") : child.textContent,
    close: child.dataset?.close ?? "",
  })),
});

function span(text, name) {
  const node = document.createElement("span");
  node.textContent = text;
  if (name) {
    node.className = name;
  }
  return node;
}

/** Shows `line` with `count` of its characters typed and the caret in it. */
function draw(line, source, count) {
  const { isFormed, parts } = typed(source, count);
  line.node.classList.toggle("raw", !isFormed);
  const nodes = parts.map(({ piece, text, isMark }) => {
    if (piece < 0 || line.children[piece].nodeType === Node.TEXT_NODE) {
      return span(text, isMark ? "w-mark" : "");
    }
    const styled = line.children[piece].cloneNode();
    styled.textContent = text;
    return styled;
  });
  if (isFormed && line.node.classList.contains("w-title")) {
    nodes.unshift(span(line.lead.trim(), "w-margin"));
  }
  line.node.replaceChildren(...nodes, caret);
}

function showWords() {
  const written = [...note.querySelectorAll(".w-line, th, td")].map((part) => part.textContent);
  const count = wordsIn(written.join(" "));
  words.textContent = words.dataset.text.replace(/\d+/, count);
  words.hidden = count === 1;
  oneWord.hidden = count !== 1;
}

/** Puts the page's own `line` back. */
function restore(line) {
  line.node.classList.remove("raw", "open");
  line.node.replaceChildren(...line.children);
  line.node.hidden = false;
}

function showControls(isWriting) {
  skip.hidden = !isWriting;
  again.hidden = isWriting || still.matches;
}

/** The whole note, at once. */
function finish() {
  run += 1;
  for (const line of [...lines, ...cells]) {
    restore(line);
  }
  table.hidden = false;
  menu.hidden = true;
  holder.querySelector(".w-slash")?.remove();
  showWords();
  showControls(false);
}

/** An empty note, with the caret where writing starts. */
function clear() {
  for (const line of lines) {
    line.node.hidden = true;
  }
  for (const cell of cells) {
    cell.node.replaceChildren();
  }
  lines[0].node.hidden = false;
  draw(lines[0], read(lines[0]), 0);
  table.hidden = true;
  showWords();
  showControls(true);
}

async function write() {
  run += 1;
  const mine = run;
  const isStale = () => mine !== run;
  const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

  /** Types `line`; false when another run took over. */
  async function type(line) {
    const source = read(line);
    const text = sourceOf(source);
    line.node.hidden = false;
    for (let count = 0; count <= text.length; count += 1) {
      draw(line, source, count);
      showWords();
      await wait(waitAfter(text[count - 1]));
      if (isStale()) {
        return false;
      }
    }
    return true;
  }

  await wait(LINE_PAUSE);
  if (isStale()) {
    return;
  }
  for (const line of lines) {
    if (!(await type(line))) {
      return;
    }
    await wait(LINE_PAUSE);
    if (isStale()) {
      return;
    }
    restore(line);
  }

  const slash = span("", "w-slash");
  holder.prepend(slash);
  menu.hidden = false;
  for (let count = 1; count <= TABLE.length; count += 1) {
    slash.replaceChildren(TABLE.slice(0, count), caret);
    await wait(count === 1 ? MENU_PAUSE : waitAfter(TABLE[count - 1]) * 2);
    if (isStale()) {
      return;
    }
  }
  await wait(LINE_PAUSE);
  if (isStale()) {
    return;
  }
  slash.remove();
  menu.hidden = true;
  table.hidden = false;
  for (const cell of cells) {
    cell.node.classList.add("open");
    if (!(await type(cell))) {
      return;
    }
    await wait(CELL_PAUSE);
    if (isStale()) {
      return;
    }
    restore(cell);
  }
  finish();
}

/** Starts the note again, in the language the page is in now. */
export function restartDemo() {
  words.dataset.text = words.textContent;
  finish();
  if (still.matches) {
    return;
  }
  clear();
  if (hasBeenSeen) {
    write();
  }
}

skip.addEventListener("click", () => {
  finish();
  again.focus();
});
again.addEventListener("click", () => {
  clear();
  write();
  skip.focus();
});
still.addEventListener("change", () => finish());

words.dataset.text = words.textContent;
new IntersectionObserver(
  (entries, observer) => {
    if (entries.some((entry) => entry.isIntersecting)) {
      observer.disconnect();
      hasBeenSeen = true;
      if (!still.matches) {
        write();
      }
    }
  },
  { threshold: 0.35 },
).observe(note);
