// A note on screen, in one column or, far enough away, in several (FR-35 to
// FR-37). The library lays text out in a single column, so each one is a view
// of its own: all have the same state and take the same transactions, and each
// is moved up to where the one before it ends. They are not scrolled: WebKitGTK
// may then go on showing what a column had before, and having it drawn again
// takes a layer of its own, where text is heavier (scroller.js). How many fit
// and where to cut is in ../lib/columns.js.

import { columnsIn, cutOf } from "../lib/columns.js";
import { isRefused } from "../lib/frozen.js";
import { scrollToShow } from "../lib/scrolling.js";
import { GLIDE, scaleAt, scaleOf } from "../lib/zoom.js";
import { EditorSelection, EditorView, Prec } from "../vendor/codemirror.js";
import { scroller } from "./scroller.js";
import { caretIn, hasFocus, rowsAt, syncTables } from "./table.js";

/** The size of the text at 100%, as in style.css, in pixels. */
const SIZE = 18;
/** How often a place may be looked for again while the note is being measured. */
const TRIES = 30;

/** The room kept over and under the caret, in pixels. */
const MARGIN = 5;

/** Whether the desktop asks for less motion. */
const isStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * Where a note is: `pos`, the start of the first line on screen, and `offset`,
 * how far that line is above the top, in pixels at 100%.
 * @typedef {{ pos: number, offset: number }} Place
 */

export class Columns {
  /**
   * @param {HTMLElement} host where they go
   * @param {(docChanged: boolean) => void} onChange told after every change
   */
  constructor(host, onChange) {
    this.host = host;
    /** Over the columns while they change, since their text is in other places at once. */
    this.veil = document.createElement("div");
    this.veil.className = "veil";
    host.before(this.veil);
    this.onChange = onChange;
    this.views = [];
    this.state = null;
    this.zoom = 0;
    /** The scale the text is drawn at, on its way to that of `zoom`. */
    this.scale = 1;
    this.gliding = 0;
    /** Whether the text takes the whole width (FR-60). */
    this.wide = false;
    this.count = 1;
    this.width = 0;
    /** Where the note is, and whether it is still being taken there. */
    this.top = { pos: 0, offset: 0 };
    this.goal = false;
    /** Whether the caret is to come into sight. */
    this.chase = false;
    this.margin = MARGIN;
    this.tries = 0;
    /** What each column shows: from `top` to `bottom` of the whole note, in its view. */
    this.ends = [];
    this.queued = false;
    host.addEventListener("scroll", () => this.scrolled(), true);
  }

  /** What the views need besides the note's own. */
  get extensions() {
    return [
      // The library scrolls only what the user can scroll by themselves: see follow() and bring().
      Prec.highest(EditorView.scrollHandler.of(() => true)),
      EditorView.mouseSelectionStyle.of((_, event) =>
        this.count > 1 && event.detail === 1 ? this.dragging(event) : null,
      ),
      EditorView.updateListener.of(({ geometryChanged }) => geometryChanged && this.later()),
    ];
  }

  /** Shows `state`, at `place` and with this zoom, with the focus where it was. */
  show(state, place, zoom) {
    const focus = this.focused !== undefined;
    this.state = state;
    if (this.views.length === 0) {
      const { scrollDOM } = this.add();
      scroller(scrollDOM, { isOn: () => this.count === 1 });
      new ResizeObserver(() => this.resize()).observe(this.host);
    } else {
      for (const view of this.views) {
        view.setState(state);
      }
    }
    this.top = place;
    this.setZoom(zoom);
    this.sync(focus);
  }

  add() {
    const box = document.createElement("div");
    box.className = "column";
    this.host.append(box);
    const view = new EditorView({
      parent: box,
      state: this.state,
      dispatchTransactions: (transactions) => this.take(transactions),
    });
    this.views.push(view);
    syncTables(view);
    return view;
  }

  /** Takes the views from `from` on out, with the focus in one that stays. */
  drop(from) {
    const focus = this.focused;
    for (const view of this.views.splice(from)) {
      const box = view.dom.parentElement;
      view.destroy();
      box.remove();
    }
    if (focus && !this.views.includes(focus)) {
      syncTables(this.views[0], true);
    }
  }

  take(transactions) {
    if (transactions.some(isRefused)) {
      return;
    }
    this.state = transactions.at(-1).state;
    for (const { changes, scrollIntoView } of transactions) {
      this.top = { ...this.top, pos: changes.mapPos(this.top.pos) };
      if (scrollIntoView) {
        this.goal = false;
        this.chase = true;
        this.margin = MARGIN;
        this.tries = 0;
      }
    }
    for (const view of this.views) {
      view.update(transactions);
    }
    this.onChange(transactions.some(({ docChanged }) => docChanged));
    this.later();
  }

  /** Brings the caret, or the match the search went to, into sight, `margin` clear of the edges. */
  chaseCaret(margin = MARGIN) {
    this.goal = false;
    this.chase = true;
    this.margin = margin;
    this.tries = 0;
    this.later();
  }

  dispatch(...specs) {
    this.views[0].dispatch(...specs);
  }

  /** The view with the focus, if one has it. */
  get focused() {
    return this.views.find(hasFocus);
  }

  /** Draws the tables as the selection has them; `focus` puts the focus in the note. */
  sync(focus = false) {
    const at = Math.max(0, this.columnOfCaret());
    this.views.forEach((view, index) => {
      syncTables(view, focus && index === at);
    });
  }

  setZoom(zoom) {
    cancelAnimationFrame(this.gliding);
    this.zoom = zoom;
    this.setScale(scaleOf(zoom));
  }

  setScale(scale) {
    this.scale = scale;
    this.host.style.fontSize = `${SIZE * scale}px`;
    this.resize();
  }

  /** Goes to `zoom` smoothly (FR-35), unless the desktop asks for no motion. */
  zoomTo(zoom) {
    const from = this.scale;
    const { count } = this;
    this.setZoom(zoom);
    if (count > 1 || this.count > 1) {
      this.fadeIn();
      return;
    }
    if (isStill()) {
      return;
    }
    const to = this.scale;
    const start = performance.now();
    const step = (now) => {
      const passed = Math.max(0, now - start);
      if (passed < GLIDE) {
        this.setScale(scaleAt(from, to, passed));
        this.gliding = requestAnimationFrame(step);
      } else {
        this.setScale(to);
      }
      this.stay();
    };
    this.setScale(from);
    this.stay();
    this.gliding = requestAnimationFrame(step);
  }

  /** Gives the text the whole width, or a column to be read (FR-60). */
  setWide(wide) {
    if (wide !== this.wide) {
      this.wide = wide;
      this.host.classList.toggle("wide", wide);
      this.resize();
      this.fadeIn();
    }
  }

  fadeIn() {
    if (!isStill()) {
      this.veil.animate({ opacity: [0.8, 0] }, { duration: GLIDE * 1.5, easing: "ease-out" });
    }
  }

  /** Takes the only column back to its place at once, before it is painted. */
  stay() {
    const [view] = this.views;
    for (let n = 0; n < 2; n++) {
      view.requestMeasure();
      // Asking for a height has the library measure now.
      view.elementAtHeight(0);
      this.goBack();
    }
  }

  resize() {
    if (this.views.length === 0) {
      return;
    }
    const { count, width } = columnsIn(
      this.host.clientWidth,
      SIZE * this.scale,
      this.zoom,
      this.wide,
    );
    this.count = count;
    this.width = width;
    this.host.classList.toggle("many", count > 1);
    this.host.style.setProperty("--tall", `${this.tall}px`);
    if (count === 1) {
      this.drop(1);
      this.ends = [];
      const { dom } = this.views[0];
      dom.style.top = "";
      Object.assign(dom.parentElement.style, { width: "", height: "" });
    }
    // The first line on screen stays there, however the text now breaks.
    this.goal = true;
    this.tries = 0;
    for (const view of this.views) {
      view.requestMeasure();
    }
    this.later();
  }

  /** How tall a column is. */
  get tall() {
    const { paddingTop, paddingBottom } = getComputedStyle(this.host);
    return (
      this.host.clientHeight - Number.parseFloat(paddingTop) - Number.parseFloat(paddingBottom)
    );
  }

  later() {
    if (!this.queued) {
      this.queued = true;
      requestAnimationFrame(() => {
        this.queued = false;
        if (this.count > 1) {
          this.layOut();
        } else if (this.goal) {
          this.goBack();
        } else if (this.chase) {
          this.bring();
        }
      });
    }
  }

  // One column

  scrolled() {
    if (this.count > 1) {
      // Not by us: the browser showing a caret, or the library measuring.
      this.later();
      return;
    }
    if (this.goal) {
      return;
    }
    const [view] = this.views;
    const y = view.scrollDOM.getBoundingClientRect().top - view.documentTop;
    const { from, top } = view.lineBlockAtHeight(y);
    this.top = { pos: from, offset: (y - top) / this.scale };
  }

  /** Scrolls to where the note was, until the lines on the way are measured. */
  goBack() {
    const [view] = this.views;
    const { scrollDOM } = view;
    const { pos, offset } = this.top;
    const before = scrollDOM.scrollTop;
    const wanted =
      pos === 0 && offset === 0
        ? 0
        : view.lineBlockAt(Math.min(pos, this.state.doc.length)).top +
          offset * this.scale +
          view.documentPadding.top;
    scrollDOM.scrollTop = wanted;
    // Not there yet when the note is still too short, for not being measured.
    const isThere = Math.max(Math.abs(wanted - before), Math.abs(wanted - scrollDOM.scrollTop)) < 2;
    this.tries += isThere ? TRIES / 5 : 1;
    this.goal = this.tries < TRIES;
    if (this.goal) {
      view.requestMeasure();
      this.later();
    }
  }

  /** Scrolls to the caret, until the lines on the way are measured. */
  bring() {
    const [view] = this.views;
    const { scrollDOM } = view;
    const { scrollTop, clientHeight } = scrollDOM;
    const origin = scrollDOM.getBoundingClientRect().top - scrollTop;
    const caret = caretIn(view);
    const line = view.lineBlockAt(this.state.selection.main.head);
    const { top, bottom } = caret ?? {
      top: view.documentTop + line.top,
      bottom: view.documentTop + line.top,
    };
    const wanted = scrollToShow(
      { top: top - origin, bottom: bottom - origin },
      {
        scroll: scrollTop,
        height: clientHeight,
        margin: this.margin,
        // Under the padding, but not a line under it.
        start: view.documentPadding.top * 1.5,
      },
    );
    scrollDOM.scrollTop = wanted;
    this.tries += 1;
    const isThere = caret !== null && Math.abs(scrollDOM.scrollTop - scrollTop) < 1;
    this.chase = !isThere && this.tries < TRIES;
    if (this.chase) {
      view.requestMeasure();
      this.later();
    }
  }

  // Several columns

  /** Puts each column where the one before it ends, until nothing moves. */
  layOut() {
    const { scale } = this;
    const pos = Math.min(this.top.pos, this.state.doc.length);
    let start = { pos, down: 0 };
    let moved = false;
    if (this.top.offset > 0) {
      const [view] = this.views;
      start = this.cut(view, view.lineBlockAt(pos).top + this.top.offset * scale + 1);
      start = start.done ? { pos, down: 0 } : start;
    }
    this.ends = [];
    for (let at = 0; ; at += 1) {
      const view = this.views[at] ?? this.add();
      const box = view.dom.parentElement;
      const top = view.lineBlockAt(start.pos).top + start.down;
      // Rounded up, or the feet of the line before would show.
      const up = `${-Math.ceil(top)}px`;
      if (view.dom.style.top !== up) {
        view.dom.style.top = up;
        moved = true;
      }
      view.scrollDOM.scrollTop = 0;
      const end = this.cut(view, top + this.tall);
      const height = `${Math.max(1, end.y - top)}px`;
      moved ||= box.style.height !== height;
      Object.assign(box.style, { width: `${this.width}px`, height });
      this.ends.push({ view, start, top, bottom: end.y });
      if (end.done || at + 1 === this.count) {
        this.ended = end.done;
        this.drop(at + 1);
        break;
      }
      start = end;
    }
    this.host.scrollTop = 0;
    this.goal = false;
    this.tries += 1;
    const chased = this.follow();
    if ((moved || chased) && this.tries < TRIES) {
      for (const view of this.views) {
        view.requestMeasure();
      }
      this.later();
    } else {
      this.tries = 0;
    }
  }

  /**
   * The last place at or over `limit`, a height in the note, that cuts no line
   * of text and no row of a table: `y`, its height, and the line that goes on
   * under it, `down` from its top. `done` when the note ends before that.
   */
  cut(view, limit) {
    const last = view.lineBlockAt(this.state.doc.length).bottom;
    if (last <= limit) {
      return { y: last, done: true };
    }
    const block = view.lineBlockAtHeight(limit);
    const best = cutOf(this.partsOf(view, block), limit);
    if (best !== null && best < block.bottom - 1) {
      return { pos: block.from, down: best - block.top, y: best };
    }
    // What is taller than a column has to be cut somewhere.
    return block.height > this.tall
      ? { pos: block.from, down: limit - block.top, y: limit }
      : { pos: block.from, down: 0, y: block.top };
  }

  /** The lines of text of a block of the note, or its rows, where they are in the note. */
  partsOf(view, { from }) {
    let rects = rowsAt(view, from);
    if (!rects) {
      const { node } = view.domAtPos(from);
      const line = (node.nodeType === Node.TEXT_NODE ? node.parentElement : node).closest(
        ".cm-line",
      );
      const range = document.createRange();
      if (!line) {
        return [];
      }
      range.selectNodeContents(line);
      rects = [...range.getClientRects()];
    }
    return rects.map(({ top, bottom }) => ({
      top: top - view.documentTop,
      bottom: bottom - view.documentTop,
    }));
  }

  /** The column that shows the caret, or -1. */
  columnOfCaret() {
    return this.ends.findIndex(({ view, top, bottom }) => {
      const caret = caretIn(view);
      const y = caret && caret.top - view.documentTop + 2;
      return caret !== null && y >= top && y < bottom;
    });
  }

  /** Takes the focus to the column with the caret, and the columns to the caret when it moved. */
  follow() {
    const at = this.columnOfCaret();
    if (at >= 0) {
      this.chase = false;
      const { focused } = this;
      if (focused && this.ends[at].view !== focused) {
        syncTables(this.ends[at].view, true);
      }
      return false;
    }
    if (!this.chase) {
      return false;
    }
    const { view, top } = this.ends[0];
    const caret = caretIn(view);
    const y = caret
      ? caret.top - view.documentTop
      : view.lineBlockAt(this.state.selection.main.head).top;
    this.goTo(y < top ? y - this.tall / 2 : y - this.tall * (this.count - 1));
    return true;
  }

  /** Starts the first column at the height `y` of the note, or a little over. */
  goTo(y) {
    const place = y > 0 ? this.cut(this.views[0], y) : { pos: 0, down: 0 };
    if (!place.done) {
      this.top = { pos: place.pos, offset: place.down / this.scale };
    }
    this.later();
  }

  /** Goes a column further, or back. */
  turn(forward) {
    if (!forward) {
      this.goTo(this.ends[0].top - this.tall);
    } else if (!this.ended) {
      const { pos, down } = this.ends[1].start;
      this.top = { pos, offset: down / this.scale };
      this.later();
    }
  }

  /** Where in the note the pointer is, over whichever column. */
  placeAt({ clientX, clientY }) {
    const beside = ({ view }) =>
      clientX < view.dom.parentElement.getBoundingClientRect().right + this.width / 20;
    const { view } = this.ends.find(beside) ?? this.ends.at(-1);
    const box = view.dom.parentElement.getBoundingClientRect();
    const y = Math.min(box.bottom - 3, Math.max(box.top + 1, clientY));
    return view.posAtCoords({ x: clientX, y }, false);
  }

  /** Selecting with the mouse, over one column or several. */
  dragging(event) {
    let start = this.placeAt(event);
    return {
      update: ({ changes }) => {
        start = changes.mapPos(start);
      },
      get: (now, extend) =>
        EditorSelection.single(
          extend ? this.state.selection.main.anchor : start,
          this.placeAt(now),
        ),
    };
  }
}
