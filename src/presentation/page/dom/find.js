// The search bar, over the top right of the page (FR-11), in the manner of
// csview's. What it finds is in ../lib/find.js.

import { keyOf } from "../lib/shortcuts.js";

const $ = (id) => document.getElementById(id);

export class FindBar {
  /** @param {import("./editor.js").Editor} editor */
  constructor(editor) {
    this.editor = editor;
    /** Where in the note the search started: typing goes on from there. */
    this.start = 0;
    const field = $("find-text");
    field.addEventListener("input", () => {
      editor.look(field.value);
      editor.findFrom(this.start);
      this.draw();
    });
    $("find-previous").addEventListener("click", () => this.step(false));
    $("find-next").addEventListener("click", () => this.step(true));
    $("find-close").addEventListener("click", () => this.hide());
    // A button takes no focus from the field.
    $("find").addEventListener("mousedown", (event) => {
      if (event.target !== field) {
        event.preventDefault();
      }
    });
    $("find").addEventListener("keydown", (event) => {
      const key = keyOf(event);
      if (key === "Escape") {
        event.preventDefault();
        this.hide();
      } else if (key === "Enter" && event.target === field && !event.isComposing) {
        event.preventDefault();
        this.step(!event.shiftKey);
      }
    });
    // The cell of a match opens when the note has the focus again.
    $("find").addEventListener("focusout", () => setTimeout(() => editor.page.sync()));
    $("find").addEventListener("focusin", () => editor.page.sync());
  }

  get open() {
    return !$("find").hidden;
  }

  /** Opens the bar, with the text selected in the note to look for, if any is. */
  show() {
    const field = $("find-text");
    if (document.activeElement !== field) {
      field.value = this.editor.selectedText || field.value;
      this.start = this.editor.searchStart;
    }
    $("find").hidden = false;
    field.focus();
    field.select();
    this.editor.look(field.value);
    this.draw();
  }

  /** Closes the bar, with the match it was at selected in the note. */
  hide() {
    $("find").hidden = true;
    this.editor.look("");
    this.editor.focus();
  }

  step(forward) {
    this.editor.findNext(forward);
    this.start = this.editor.searchStart;
    this.draw();
  }

  /** Says how many matches there are; the note may have changed. */
  draw() {
    if (this.open) {
      const count = this.editor.matchCount;
      if ($("find-count").textContent !== count) {
        $("find-count").textContent = count;
      }
    }
  }
}
