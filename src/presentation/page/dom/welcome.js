// The first run: where to keep the notes (FR-21), and importing them (FR-76).

const $ = (id) => document.getElementById(id);

export class Welcome {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {{ use: (folder: string) => void, bringIn: (folder: string) => void }} actions
   *   told the folder, as it was written: to use it, and to import to it
   */
  constructor(t, { use, bringIn }) {
    this.t = t;
    $("welcome").addEventListener("submit", (event) => {
      event.preventDefault();
      use($("welcome-folder").value);
    });
    $("welcome-import").addEventListener("click", () => bringIn($("welcome-folder").value));
    $("welcome-folder").addEventListener("input", () => this.say(""));
  }

  /** Asks, proposing `folder`. */
  show(folder) {
    document.body.classList.add("welcoming");
    $("welcome").hidden = false;
    $("welcome-folder").value = folder;
    $("welcome-folder").focus();
  }

  /** The folder was refused, for `reason`, or for not saying the whole way when it is null. */
  refuse(reason) {
    this.say(reason === null ? this.t("welcome.whole_way") : this.t("welcome.refused", { reason }));
    $("welcome-folder").focus();
  }

  say(text) {
    $("welcome-error").textContent = text;
    $("welcome-folder").ariaInvalid = String(text !== "");
  }

  hide() {
    document.body.classList.remove("welcoming");
    $("welcome").hidden = true;
  }
}
