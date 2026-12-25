// The question about closing notes with unsaved changes (FR-55), adapted from
// csview. What it says is in ../lib/closing.js.

import { closeQuestion } from "../lib/closing.js";
import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

export class CloseQuestion extends Modal {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {(choice: string, ids: number[]) => void} answer told what the
   *   user chose for the notes in the tabs `ids`
   */
  constructor(t, answer) {
    super("closing");
    this.t = t;
    this.answer = answer;
    this.ids = null;
    for (const choice of ["save", "discard"]) {
      $(`closing-${choice}`).addEventListener("click", () => this.choose(choice));
    }
  }

  /** Asks about `notes`, those with unsaved changes, before closing or `exporting` them. */
  ask(notes, exporting) {
    const question = closeQuestion(
      this.t,
      notes.map(({ name }) => name),
      exporting,
    );
    this.ids = notes.map(({ id }) => id);
    $("closing-title").textContent = question.title;
    $("closing-text").textContent = question.text;
    $("closing-notes").hidden = question.list.length === 0;
    $("closing-notes").replaceChildren(
      ...question.list.map((name) => {
        const item = document.createElement("li");
        item.textContent = name;
        return item;
      }),
    );
    $("closing-save").textContent = question.save;
    $("closing-discard").textContent = question.discard;
    this.show();
  }

  choose(choice) {
    const ids = this.ids;
    this.ids = null;
    this.hide();
    this.answer(choice, ids);
  }

  /** Closed any other way, nothing closes. */
  hide() {
    super.hide();
    if (this.ids) {
      this.choose("cancel");
    }
  }

  /** Saving is what loses nothing. */
  initial() {
    return $("closing-save");
  }
}
