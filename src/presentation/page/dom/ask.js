// A dialog that says something and offers what to do about it. What it says is
// in ../lib/questions.js.

import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

export class Ask extends Modal {
  constructor() {
    super("ask");
    this.answer = null;
  }

  /**
   * @param {import("../lib/questions.js").Question} question
   * @param {(action: string | null) => void} answer told what was chosen, or
   *   null when it was closed with nothing done
   */
  ask({ title, text, buttons }, answer) {
    this.answer = answer;
    $("ask-title").textContent = title;
    $("ask-text").textContent = text;
    $("ask-buttons").replaceChildren(
      ...buttons.map(({ label, action, primary }) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = primary ? "primary" : "secondary";
        button.textContent = label;
        button.addEventListener("click", () => this.choose(action));
        return button;
      }),
    );
    this.show();
    // One question may take the place of another, and its buttons with it.
    this.initial().focus();
  }

  choose(action) {
    const { answer } = this;
    this.answer = null;
    this.hide();
    answer(action);
  }

  hide() {
    super.hide();
    if (this.answer) {
      this.choose(null);
    }
  }

  initial() {
    return this.element.querySelector(".primary");
  }
}
