// Opening a note by its name, with a preview of it (FR-25). Which notes are
// found, and in what order, is in ../lib/search.js.

import { ranked } from "../lib/search.js";
import { parentOf } from "../lib/tree.js";
import { LOCK } from "./icons.js";
import { writeName } from "./marked.js";
import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

/** More than these are not drawn: the search is what narrows the list. */
const MOST = 200;

export class Opener extends Modal {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {(a: string, b: string) => number} compare
   * @param {{ open: (path: string) => void, preview: (path: string) => void,
   *   show: (text: string, folder: string) => void }} actions `preview` asks for the
   *   text of a note, which {@link previewed} is then told; `show` draws it,
   *   as a note in `folder`
   */
  constructor(t, compare, actions) {
    super("opener");
    this.t = t;
    this.compare = compare;
    this.actions = actions;
    this.notes = [];
    this.found = [];
    this.at = 0;
    const field = $("opener-search");
    field.addEventListener("input", () => this.search());
    field.addEventListener("keydown", (event) => this.key(event));
    // The caret stays in the field.
    $("opener-list").addEventListener("mousedown", (event) => event.preventDefault());
    $("opener-list").addEventListener("click", (event) => {
      const row = event.target.closest(".found");
      if (row) {
        this.pick([...row.parentElement.children].indexOf(row));
        this.choose();
      }
    });
  }

  /** Takes what the notes folder holds. */
  setEntries(entries) {
    this.notes = entries.filter(({ folder }) => !folder);
    if (this.open) {
      this.search(this.found[this.at]?.path);
    }
  }

  show() {
    $("opener-search").value = "";
    super.show();
    this.search();
  }

  initial() {
    return $("opener-search");
  }

  stops() {
    return [$("opener-search")];
  }

  /** Lists what the field asks for, with the note at `path` highlighted, or the first. */
  search(path) {
    const query = $("opener-search").value;
    const all = ranked(this.notes, query, this.compare);
    this.found = all.slice(0, MOST);
    const total = this.notes.length;
    const many = total === 1 ? this.t("opener.one") : this.t("opener.all", { total });
    $("opener-count").textContent =
      query.trim() === "" ? many : this.t("opener.some", { count: all.length, total });
    $("opener-none").hidden = all.length > 0;
    $("opener-list").replaceChildren(
      ...this.found.map((note, index) => {
        const row = document.createElement("div");
        row.className = "found";
        row.role = "option";
        row.id = `opener-${index}`;
        const name = document.createElement("span");
        writeName(name, note.name, note.match);
        const folder = document.createElement("span");
        folder.className = "hint";
        folder.textContent = note.path.split("/").slice(0, -1).join(" / ");
        row.append(name, folder);
        if (note.locked) {
          name.insertAdjacentHTML("afterend", LOCK);
        }
        return row;
      }),
    );
    this.pick(
      Math.max(
        0,
        this.found.findIndex((note) => note.path === path),
      ),
    );
  }

  /** Highlights the note `at`, and asks for its preview. */
  pick(at) {
    this.at = at;
    const rows = $("opener-list").children;
    [...rows].forEach((row, index) => {
      row.ariaSelected = String(index === at);
    });
    rows[at]?.scrollIntoView({ block: "nearest" });
    $("opener-search").setAttribute("aria-activedescendant", rows[at]?.id ?? "");
    const isPrivate = Boolean(this.found[at]?.locked);
    $("opener-private").hidden = !isPrivate;
    if (isPrivate) {
      $("opener-unread").hidden = true;
      this.actions.show("", "");
    } else if (this.found[at]) {
      this.actions.preview(this.found[at].path);
    } else {
      this.actions.show("", "");
    }
  }

  /** The text of the note at `path`, or null when it cannot be shown. */
  previewed(path, text) {
    const note = this.found[this.at];
    if (this.open && note?.path === path && !note.locked) {
      this.actions.show(text ?? "", parentOf(path));
      $("opener-unread").hidden = text !== null;
    }
  }

  choose() {
    const note = this.found[this.at];
    if (note) {
      this.hide();
      this.actions.open(note.path);
    }
  }

  key(event) {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (by) {
      event.preventDefault();
      this.pick(Math.min(Math.max(this.at + by, 0), Math.max(0, this.found.length - 1)));
    } else if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      this.choose();
    }
  }
}
