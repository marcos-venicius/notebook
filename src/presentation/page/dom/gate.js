// What a tab shows in place of a locked note, until the word is typed (FR-70).

import { isWord, WORD } from "../lib/private.js";

const $ = (id) => document.getElementById(id);

export class Gate {
  /**
   * @param {(id: number) => void} reveal asks for the note of a tab to be shown
   * @param {() => void} leave gives the focus to the note
   */
  constructor(reveal, leave) {
    this.leave = leave;
    /** The tab it stands in, or null when the note on screen shows. */
    this.tab = null;
    this.field = $("gate-word");
    this.field.placeholder = WORD;
    this.field.addEventListener("input", () => {
      $("gate-wrong").hidden = true;
    });
    $("gate").addEventListener("submit", (event) => {
      event.preventDefault();
      if (isWord(this.field.value)) {
        reveal(this.tab);
      } else {
        $("gate-wrong").hidden = false;
        this.field.select();
      }
    });
  }

  get open() {
    return this.tab !== null;
  }

  focus() {
    this.field.focus();
  }

  /** Stands before the note of `tab`, or goes away when it may be seen. */
  draw({ id, hidden }) {
    const tab = hidden ? id : null;
    if (tab === this.tab) {
      return;
    }
    // Asked before the note stops taking the focus.
    const { activeElement, body } = document;
    const had = activeElement === body || $("sheet").contains(activeElement);
    this.tab = tab;
    this.field.value = "";
    $("gate-wrong").hidden = true;
    $("gate").hidden = !hidden;
    $("note").inert = hidden;
    $("sheet").classList.toggle("private", hidden);
    if (had) {
      if (hidden) {
        this.focus();
      } else {
        this.leave();
      }
    }
  }
}
