// The settings (FR-43). Every choice goes to Rust at once, which keeps it and
// says what the settings then are; there is nothing to save here.

import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

export class SettingsScreen extends Modal {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {(message: object) => void} send message to Rust
   * @param {() => void} clean looks for the images that no note has
   */
  constructor(t, send, clean) {
    super("settings");
    this.t = t;
    this.folder = "";
    /** Whether a folder was asked for, with no answer yet. */
    this.asked = false;
    this.element.addEventListener("change", ({ target: { name, value } }) => {
      if (name) {
        send({ type: "settings", [name]: name === "helix" ? value === "on" : value });
      }
    });
    $("settings-form").addEventListener("submit", (event) => {
      event.preventDefault();
      this.asked = true;
      send({ type: "use_folder", folder: $("settings-folder").value });
    });
    $("settings-folder").addEventListener("input", () => this.say(""));
    $("settings-clean").addEventListener("click", () => {
      this.hide();
      clean();
    });
    for (const type of ["export", "import"]) {
      $(`settings-${type}`).addEventListener("click", () => {
        // What is asked and said next shows over the notes.
        this.hide();
        send({ type });
      });
    }
  }

  show() {
    $("settings-folder").value = this.folder;
    this.say("");
    super.show();
  }

  initial() {
    return this.element.querySelector("input:checked");
  }

  stops() {
    return [...this.element.querySelectorAll("button, input:checked, input[type=text]")];
  }

  /** What the settings are, by the name of each choice. */
  draw(choices) {
    for (const input of this.element.querySelectorAll("input[type=radio]")) {
      input.checked = input.value === choices[input.name];
    }
  }

  /** The notes are in `folder`. */
  setFolder(folder) {
    this.folder = folder;
    if (this.asked) {
      this.asked = false;
      $("settings-folder").value = folder;
      this.say(this.t("settings.used", { folder }));
    }
  }

  /** The folder asked for cannot be used. */
  refuse(reason) {
    this.asked = false;
    const why =
      reason === null ? this.t("welcome.whole_way") : this.t("welcome.refused", { reason });
    this.say(why, true);
    $("settings-folder").focus();
  }

  say(text, isProblem = false) {
    $("settings-said").textContent = text;
    $("settings-said").classList.toggle("problem", isProblem);
  }
}
