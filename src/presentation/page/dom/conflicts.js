// The question about the files of an import that have another in their place
// (FR-76): one choice for each, and one for all. What can be chosen is in
// ../lib/transfer.js.

import { CHOICES, FIRST_CHOICE, sharedChoice } from "../lib/transfer.js";
import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

export class Conflicts extends Modal {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {(choices: object | null) => void} answer told what was chosen for
   *   each file, by its path, or null to import nothing
   */
  constructor(t, answer) {
    super("conflicts");
    this.t = t;
    this.answer = answer;
    this.files = null;
    $("conflicts-import").addEventListener("click", () => this.finish(this.chosen()));
    this.element.addEventListener("change", ({ target }) => {
      if (target.name === "all") {
        for (const input of $("conflicts-list").querySelectorAll("input")) {
          input.checked = input.value === target.value;
        }
      } else {
        this.drawAll();
      }
    });
  }

  /** @param {{ path: string, name: string }[]} files */
  ask(files) {
    this.files = files;
    $("conflicts-list").replaceChildren(
      ...files.map(({ name }, index) => this.row(name, `file-${index}`)),
    );
    $("conflicts-all").replaceChildren(this.row(this.t("conflicts.all"), "all"));
    $("conflicts-all").hidden = files.length === 1;
    this.drawAll();
    this.show();
  }

  /** One name, with its choices. */
  row(name, group) {
    const row = document.createElement("fieldset");
    const legend = document.createElement("legend");
    legend.textContent = name;
    const choices = document.createElement("div");
    choices.className = "choices";
    for (const choice of CHOICES) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "radio";
      input.name = group;
      input.value = choice;
      input.checked = choice === FIRST_CHOICE;
      const text = document.createElement("span");
      text.textContent = this.t(`conflicts.${choice}`);
      label.append(input, text);
      choices.append(label);
    }
    row.append(legend, choices);
    return row;
  }

  /** What is chosen for each file, by its path. */
  chosen() {
    const inputs = $("conflicts-list").querySelectorAll("input:checked");
    return Object.fromEntries(this.files.map(({ path }, index) => [path, inputs[index].value]));
  }

  /** The choice for all shows only while every file has it. */
  drawAll() {
    const shared = sharedChoice(Object.values(this.chosen()));
    for (const input of $("conflicts-all").querySelectorAll("input")) {
      input.checked = input.value === shared;
    }
  }

  finish(choices) {
    this.files = null;
    this.hide();
    this.answer(choices);
  }

  /** Closed any other way, nothing is imported. */
  hide() {
    super.hide();
    if (this.files) {
      this.finish(null);
    }
  }

  stops() {
    return [...this.element.querySelectorAll("button, input:checked")].filter(
      (stop) => stop.closest("[hidden]") === null,
    );
  }

  initial() {
    return $("conflicts-import");
  }
}
