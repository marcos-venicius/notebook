// The help (FR-44), adapted from csview: the subjects on the left, under a
// search; what the one picked has on the right or, while searching, what
// matches in every one. What it says is in ../lib/help.js.

import { searchHelp, subjectsIn } from "../lib/help.js";
import { writeName } from "./marked.js";
import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

function element(name, className, text = "") {
  const made = document.createElement(name);
  made.className = className;
  made.textContent = text;
  return made;
}

export class HelpScreen extends Modal {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {import("../lib/shortcuts.js").Shortcut[]} shortcuts
   * @param {() => boolean} hasSync
   */
  constructor(t, shortcuts, hasSync) {
    super("help");
    this.t = t;
    this.shortcuts = shortcuts;
    this.hasSync = hasSync;
    this.picked = 0;
    $("help-search").addEventListener("input", () => this.draw());
    $("help-subjects").addEventListener("click", (event) => {
      const button = event.target.closest("button");
      if (button) {
        this.picked = [...button.parentElement.children].indexOf(button);
        $("help-search").value = "";
        this.draw();
        $("help-search").focus();
      }
    });
  }

  show() {
    super.show();
    this.draw();
    $("help-search").select();
  }

  initial() {
    return $("help-search");
  }

  stops() {
    return [...this.element.querySelectorAll("input, button")];
  }

  draw() {
    const { t, picked } = this;
    const subjects = subjectsIn(t, this.shortcuts, this.hasSync());
    const found = searchHelp(subjects, $("help-search").value);
    const listed = found ?? subjects;
    $("help-subjects").replaceChildren(
      ...listed.map(({ name, entries }, index) => {
        const button = element("button", entries.length === 0 ? "subject none" : "subject");
        button.type = "button";
        button.ariaPressed = String(!found && index === picked);
        button.append(element("span", "", name), element("span", "count", String(entries.length)));
        return button;
      }),
    );
    const total = listed.reduce((sum, { entries }) => sum + entries.length, 0);
    const results = total === 1 ? t("help.result") : t("help.results", { count: total });
    $("help-heading").textContent = found ? results : subjects[picked].name;
    $("help-intro").textContent = found ? "" : subjects[picked].intro;
    if (found && total === 0) {
      $("help-intro").textContent = t("help.none");
    }
    $("help-entries").replaceChildren(
      ...(found ?? [subjects[picked]])
        .filter(({ entries }) => entries.length > 0)
        .flatMap(({ name, entries }) => [
          ...(found ? [element("h4", "", name)] : []),
          ...entries.map((entry) => this.row(entry)),
        ]),
    );
    $("help-pane").scrollTop = 0;
  }

  row({ label, detail, ways, labelMatch, detailMatch }) {
    const row = element("div", "entry");
    const text = element("div", "what");
    const name = element("div", "");
    writeName(name, label, labelMatch ?? null);
    text.append(name);
    if (detail !== "") {
      const more = element("div", "detail");
      writeName(more, detail, detailMatch ?? null);
      text.append(more);
    }
    const how = element("div", "ways");
    how.append(
      ...ways.map(({ kind, text: way, found }) =>
        element(kind === "key" ? "kbd" : "span", `way-${kind}${found ? " found" : ""}`, way),
      ),
    );
    row.append(text, how);
    return row;
  }
}
