// How a note looks (FR-01, FR-04): which marks are hidden, which show because
// the caret is there, and the style of each stretch and line. It says so in
// plain objects, which dom/editor.js turns into what the library draws.

import { highlightTree } from "../vendor/codemirror.js";
import { blockAt } from "./code.js";
import { imageIn, noteFolder } from "./images.js";
import { HIGHLIGHTER, nameIn } from "./languages.js";
import { depthOf, partsOf } from "./lists.js";
import { isNormal } from "./mode.js";
import { codeOf, treeOf, underlinesIn } from "./note.js";

/** Items deeper than this are drawn at this depth. */
export const DEEPEST = 8;

const STYLES = { StrongEmphasis: "strong", Emphasis: "emphasis" };

/**
 * @typedef {{ kind: "hide" | "style" | "line" | "bullet" | "check" | "rule" | "language" | "image",
 *   from: number, to: number, name?: string, on?: boolean, address?: string }} Look
 */

class Looker {
  constructor(state) {
    this.state = state;
    /** @type {Look[]} */
    this.looks = [];
  }

  /**
   * Whether the caret or the selection touches `from` to `to`. In NORMAL, and in a
   * note only to be read, no mark shows for it (FR-49).
   */
  isNear(from, to) {
    if (this.state.readOnly || isNormal(this.state)) {
      return false;
    }
    const { main } = this.state.selection;
    return main.from <= to && main.to >= from;
  }

  add(kind, from, to, more = {}) {
    this.looks.push({ kind, from, to, ...more });
  }

  hide(from, to) {
    if (from < to) {
      this.add("hide", from, to);
    }
  }

  style(from, to, name) {
    if (from < to) {
      this.add("style", from, to, { name });
    }
  }

  /** The mark from `from` to `to`: dimmed when `shown`, hidden when not. */
  mark(from, to, shown, name = "mark") {
    if (shown) {
      this.style(from, to, name);
    } else {
      this.hide(from, to);
    }
  }

  /** Styles each line from `from` to `to` that is on screen. */
  lines(from, to, name) {
    const { doc } = this.state;
    const last = doc.lineAt(Math.min(to, this.to)).number;
    for (let n = doc.lineAt(Math.max(from, this.from)).number; n <= last; n++) {
      const line = doc.line(n);
      this.add("line", line.from, line.from, { name });
    }
  }

  range(from, to) {
    this.from = from;
    this.to = to;
    treeOf(this.state, to).iterate({ from, to, enter: (node) => this.enter(node) });
    for (const pair of underlinesIn(this.state, from, to)) {
      const near = this.isNear(pair.from, pair.to);
      this.style(pair.innerFrom, pair.innerTo, "underline");
      this.mark(pair.from, pair.innerFrom, near);
      this.mark(pair.innerTo, pair.to, near);
    }
  }

  /** Looks at one node; false leaves out what is inside it. */
  enter(ref) {
    const { name, from, to, node } = ref;
    if (name === "Image") {
      this.image(node);
      return false;
    }
    if (name === "Table") {
      return false;
    }
    const heading = name.match(/(ATX|Setext)Heading(\d)/);
    if (heading) {
      this.heading(node, heading[1] === "ATX", heading[2]);
    } else if (STYLES[name]) {
      this.style(from, to, STYLES[name]);
      for (const mark of node.getChildren("EmphasisMark")) {
        this.mark(mark.from, mark.to, this.isNear(from, to));
      }
    } else if (name === "Link") {
      this.link(node);
    } else if (name === "InlineCode") {
      const { innerFrom, innerTo } = codeOf(this.state, node);
      this.style(innerFrom, innerTo, "code");
      this.mark(from, innerFrom, this.isNear(from, to));
      this.mark(innerTo, to, this.isNear(from, to));
    } else if (name === "FencedCode") {
      this.fenced(node);
    } else if (name === "CodeBlock") {
      this.block(node);
    } else if (name === "CodeText") {
      this.colors(node);
    } else if (name === "Escape") {
      this.mark(from, from + 1, this.isNear(from, to));
    } else if (name === "Blockquote") {
      this.lines(from, to, "quote");
      if (node.parent.name !== "Blockquote") {
        const line = this.state.doc.lineAt(from);
        this.add("line", line.from, line.from, { name: "quote-start" });
      }
    } else if (name === "QuoteMark") {
      const line = this.state.doc.lineAt(from);
      const end = this.state.sliceDoc(to, to + 1) === " " ? to + 1 : to;
      this.mark(from, end, this.isNear(line.from, line.to));
    } else if (name === "ListItem") {
      this.item(node);
    } else if (name === "Paragraph") {
      this.continued(node);
    } else if (name === "HorizontalRule") {
      if (this.isNear(from, to)) {
        this.style(from, to, "mark");
      } else {
        this.add("rule", from, to);
      }
    }
    return true;
  }

  heading(node, atx, level) {
    const [first, closing] = node.getChildren("HeaderMark");
    const near = this.isNear(node.from, node.to);
    if (!atx) {
      // The line under the heading. With the caret there, it may be the start
      // of a list or a divider being typed: the text above waits as it was.
      if (!this.isNear(first.from, first.to)) {
        this.lines(node.from, first.from - 1, `heading heading-${level}`);
      }
      this.mark(first.from, first.to, near);
      return;
    }
    this.lines(node.from, node.to, `heading heading-${level}`);
    this.mark(first.from, Math.min(first.to + 1, node.to), near, "mark margin");
    if (closing) {
      const text = this.state.sliceDoc(first.to, closing.from);
      this.mark(first.to + Math.max(1, text.trimEnd().length), closing.to, near);
    }
  }

  /**
   * An image (FR-83), in place of its Markdown or, with the caret there, after
   * it. Where images do not show, as in a table's cell, it is plain text.
   */
  image(node) {
    const found = imageIn(this.state, node);
    if (!found || this.state.field(noteFolder, false) === undefined) {
      return;
    }
    // The library does not take more than a line out of sight.
    const isLong = this.state.doc.lineAt(node.from).to < node.to;
    const near = isLong || this.isNear(node.from, node.to);
    if (near) {
      this.style(node.from, node.to, "mark");
    }
    const { text: name, address } = found;
    this.add("image", near ? node.to : node.from, node.to, { name, address });
  }

  link(node) {
    if (!node.getChild("URL")) {
      return;
    }
    const [open, close] = node.getChildren("LinkMark");
    const near = this.isNear(node.from, node.to);
    this.style(open.to, close.from, "link");
    this.mark(open.from, open.to, near);
    this.mark(close.from, node.to, near);
  }

  /** The box of a block of code, with the depth of the item it is in. */
  block(node) {
    const { doc } = this.state;
    const depth = Math.min(depthOf(node), DEEPEST);
    this.lines(node.from, node.to, depth < 0 ? "block" : `block item depth-${depth}`);
    for (const [at, name] of [
      [node.from, "block-start"],
      [node.to, "block-end"],
    ]) {
      const { from } = doc.lineAt(at);
      this.add("line", from, from, { name });
    }
  }

  /**
   * A block between fences (FR-62), which show dimmed with the caret in it.
   * Away from it their lines stay, empty but for the name of the language.
   */
  fenced(node) {
    this.block(node);
    const { doc } = this.state;
    const block = blockAt(this.state, node.from);
    const near = this.isNear(node.from, node.to);
    const opening = doc.line(block.first);
    if (near) {
      this.style(block.open.from, opening.to, "mark");
    } else {
      this.add("language", block.open.from, opening.to, { name: nameIn(block.info) });
    }
    if (block.close) {
      this.mark(block.close.from, doc.line(block.last).to, near);
    }
    // The indentation that keeps it in an item, which the box has already.
    const last = Math.min(block.last, doc.lineAt(this.to).number);
    for (let n = Math.max(block.first + 1, doc.lineAt(this.from).number); n <= last; n++) {
      const line = doc.line(n);
      this.hide(block.quotesEnd(line), block.startOf(line));
    }
  }

  /** The colors of the code on screen, as its language has them. */
  colors({ from, to }) {
    highlightTree(
      treeOf(this.state, this.to),
      HIGHLIGHTER,
      (start, end, name) => this.style(Math.max(start, from), Math.min(end, to), name),
      Math.max(from, this.from),
      Math.min(to, this.to),
    );
  }

  /** An item's first line: the bullet, number or checkbox in place of its mark. */
  item(node) {
    const { state } = this;
    const { line, indent, mark, ordered, box, content } = partsOf(state, node);
    const depth = Math.min(depthOf(node), DEEPEST);
    this.add("line", line.from, line.from, { name: `item depth-${depth}` });
    if (ordered) {
      this.hide(indent, mark.from);
      const end = state.sliceDoc(mark.to, mark.to + 1) === " " ? mark.to + 1 : mark.to;
      this.style(mark.from, end, "number");
    }
    if (box) {
      const on = state.sliceDoc(box.from + 1, box.to - 1) !== " ";
      this.add("check", ordered ? box.from : indent, content, { on });
      if (on) {
        this.style(content, node.getChild("Task").to, "done");
      }
    } else if (!ordered) {
      this.add("bullet", indent, content);
    }
  }

  /** The lines of an item's paragraph after the item's first. */
  continued(node) {
    if (node.parent.name !== "ListItem") {
      return;
    }
    const { doc } = this.state;
    const depth = Math.min(depthOf(node), DEEPEST);
    const first = doc.lineAt(node.parent.from).number + 1;
    const last = doc.lineAt(node.to).number;
    for (let n = Math.max(first, doc.lineAt(node.from).number); n <= last; n++) {
      const line = doc.line(n);
      const [, quotes, blank] = line.text.match(/((?: {0,3}> ?)*)([ \t]*)/);
      this.add("line", line.from, line.from, { name: `item depth-${depth}` });
      this.hide(line.from + quotes.length, line.from + quotes.length + blank.length);
    }
  }
}

/**
 * How `state` looks in `ranges`, the parts of the note on screen.
 *
 * @returns {Look[]}
 */
export function lookOf(state, ranges) {
  const looker = new Looker(state);
  for (const { from, to } of ranges) {
    looker.range(from, to);
  }
  return looker.looks;
}

/**
 * `state`, all of it text to be read, in pieces that look the same: what is
 * hidden left out, and the styles of each. For a table's cell, which is drawn
 * without the library while it is not being edited.
 *
 * @param {{ from: number, to: number, name: string }[]} found more styles, of
 *   what a search found
 * @returns {{ from: number, to: number, names: string[] }[]}
 */
export function piecesOf(state, found = []) {
  const to = state.doc.length;
  const looks = [...lookOf(state, [{ from: 0, to }]), ...found];
  const cuts = [...new Set([0, to, ...looks.flatMap((look) => [look.from, look.to])])];
  cuts.sort((a, b) => a - b);
  return cuts.slice(1).flatMap((end, index) => {
    const over = looks.filter((look) => look.from <= cuts[index] && look.to >= end);
    return over.some(({ kind }) => kind === "hide")
      ? []
      : [{ from: cuts[index], to: end, names: over.map(({ name }) => name) }];
  });
}
