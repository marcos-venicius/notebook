// What a tab shows in place of a private note, until Alt+L or its button is
// held long enough (FR-70).

import { HOLD } from "../lib/private.js";

const $ = (id) => document.getElementById(id);

export class Gate {
  /**
   * @param {(id: number) => void} reveal asks for the note of a tab to be shown
   * @param {() => void} leave gives the focus to the note
   */
  constructor(reveal, leave) {
    this.reveal = reveal;
    this.leave = leave;
    /** The tab it stands in, or null when the note on screen shows. */
    this.tab = null;
    /** The bar that fills while a key or the button is held. */
    this.filling = null;
    /** Whether what was held to the end is still down. */
    this.spent = false;
    this.button = $("gate-show");
    this.listen();
  }

  listen() {
    const { button } = this;
    button.addEventListener("pointerdown", (event) => event.button === 0 && this.hold());
    button.addEventListener("pointerleave", () => this.release());
    button.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        if (!event.repeat) {
          this.hold();
        }
      }
    });
    for (const type of ["pointerup", "pointercancel", "keyup", "blur"]) {
      window.addEventListener(type, () => this.release());
    }
    // The key that showed the note goes on repeating, and must not write in it.
    window.addEventListener(
      "keydown",
      (event) => {
        if (this.spent && event.repeat) {
          event.preventDefault();
          event.stopPropagation();
        }
      },
      true,
    );
  }

  get open() {
    return this.tab !== null;
  }

  focus() {
    this.button.focus();
  }

  /** Begins to fill the bar; the note shows if nothing lets go before the end. */
  hold() {
    this.release();
    this.filling = $("gate-bar").animate([{ transform: "scaleX(0)" }, { transform: "scaleX(1)" }], {
      duration: HOLD,
    });
    this.filling.onfinish = () => {
      this.filling = null;
      this.spent = true;
      this.reveal(this.tab);
    };
  }

  release() {
    this.filling?.cancel();
    this.filling = null;
    this.spent = false;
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
    // Changing tabs lets go; the note that was just shown does not.
    if (this.filling) {
      this.release();
    }
    this.tab = tab;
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
