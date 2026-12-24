// The bar over the note. What it says is in ../lib/bar.js.

import { barOf } from "../lib/bar.js";

const $ = (id) => document.getElementById(id);

export class Bar {
  /**
   * @param {(key: string) => string} t
   * @param {(action: string) => void} run does what a button says
   */
  constructor(t, run) {
    this.t = t;
    $("bar").addEventListener("click", (event) => {
      const button = event.target.closest("button");
      if (button) {
        run(button.value);
      }
    });
  }

  /** Shows what there is to say of `tab`, and what `failure` says. */
  draw(tab, failure) {
    const bar = barOf(this.t, tab, failure);
    $("bar").hidden = bar === null;
    if (!bar) {
      return;
    }
    $("bar-text").textContent = bar.text;
    $("bar-buttons").replaceChildren(
      ...bar.buttons.map(({ action, label }, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = index === 0 ? "primary" : "secondary";
        button.value = action;
        button.textContent = label;
        return button;
      }),
    );
    $("bar-close").hidden = bar.close === null;
    $("bar-close").value = bar.close ?? "";
  }
}
