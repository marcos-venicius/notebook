// The settings (FR-43). Every choice goes to Rust at once, which keeps it and
// says what the settings then are; there is nothing to save here.

import { syncView } from "../lib/sync.js";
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
    this.send = send;
    /** How the sync is; none in a Notebook that has no sync. */
    this.sync = null;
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

  /** How the sync is (FR-77). Also after the language changes. */
  drawSync(sync = this.sync) {
    this.sync = sync;
    if (sync === null) {
      return;
    }
    const { text, note, isProblem, buttons } = syncView(sync);
    const fill = ({ key, values }) => this.t(key, values);
    $("sync-text").textContent = fill(text);
    $("sync-note").textContent = note === null ? "" : fill(note);
    $("sync-note").classList.toggle("problem", isProblem);
    const hadFocus = $("sync-buttons").contains(document.activeElement);
    const made = buttons.map(({ key, type }) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "secondary";
      button.textContent = this.t(key);
      if (type === "connect") {
        // As Google asks of who signs in with it.
        button.classList.add("google");
        const logo = document.createElement("img");
        logo.src = "/google.png";
        logo.alt = "";
        button.prepend(logo);
      }
      button.addEventListener("click", () => this.send({ type }));
      return button;
    });
    $("sync-buttons").replaceChildren(...made);
    $("settings-sync").hidden = false;
    if (hadFocus) {
      made[0].focus();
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
