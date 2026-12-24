// The note manager: draws the rows ../lib/tree.js works out, and turns the
// mouse and the keyboard into what Rust is asked for (FR-22 to FR-24, FR-50 to
// FR-54).

import { menuOf } from "../lib/menu.js";
import { deleteQuestion, takenQuestion } from "../lib/questions.js";
import {
  contentsOf,
  firstOf,
  homeFor,
  isWithin,
  leadingTo,
  markOf,
  moved,
  parentOf,
  rowsOf,
  step,
  stretchOf,
  targetOf,
} from "../lib/tree.js";
import { LOCK } from "./icons.js";
import { writeName } from "./marked.js";

const $ = (id) => document.getElementById(id);

/** The height of a row, as in style.css, in pixels. */
const ROW = 30;
/** How much further in each level is, in pixels. */
const INDENT = 18;
/** How far a press may wobble and still be a click, in pixels. */
const DRAG_SLACK = 5;
/** How long the pointer rests on a closed folder before it opens, in milliseconds. */
const REST = 600;
/** As long as the slides in style.css, and a little over, in milliseconds. */
const SETTLE = 220;
/** This close to either end of the tree, a drag scrolls it, this much a frame, in pixels. */
const EDGE = 28;
const SCROLL = 7;

/** What a row starts with: a folder, its arrow; a note, its icon, or a lock (FR-68, FR-70). */
const SIGNS =
  '<svg class="chevron" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>' +
  '<svg class="file" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3h8l5 5v13H6zM14 3v5h5" /></svg>' +
  LOCK;

export class Manager {
  /**
   * @param {(key: string, values?: object) => string} t
   * @param {(a: string, b: string) => number} compare
   * @param {{ send: (message: object) => void, open: (path: string) => void,
   *   leave: () => void, menu: import("./menu.js").Menu, ask: import("./ask.js").Ask,
   *   lock: (note: { path: string, locked: boolean }) => void,
   *   fail: (text: string) => void }} parts `leave` gives the focus to the
   *   note; `fail` says over it what went wrong
   */
  constructor(t, compare, parts) {
    this.t = t;
    this.compare = compare;
    this.parts = parts;
    this.tree = $("tree");
    this.root = "";
    this.entries = [];
    this.open = new Set();
    this.flipped = new Set();
    this.selected = null;
    this.active = null;
    this.modified = new Set();
    /** What has its name typed: `{ parent, path, folder, node, input }`. */
    this.editing = null;
    /** The last request that may be answered with a name that is taken. */
    this.asked = null;
    this.drag = null;
    this.dragged = false;
    this.nodes = new Map();
    /** How many rows were ever made, which their ids count. */
    this.made = 0;
    this.rows = [];
    this.listen();
  }

  get isOpen() {
    return !$("manager").hidden;
  }

  toggle() {
    $("manager").hidden = this.isOpen;
    $("manager-toggle").ariaExpanded = String(this.isOpen);
    if (!this.isOpen) {
      this.stopEditing();
      this.parts.leave();
      return;
    }
    this.enterTree();
  }

  /** The focus, on the note on screen. */
  enterTree() {
    this.select(this.active ?? this.selected ?? firstOf(this.rows));
    this.tree.focus();
  }

  /** Takes the focus to the manager, or back to the note from there (FR-72). */
  focus() {
    if (!this.isOpen) {
      this.toggle();
    } else if ($("manager").contains(document.activeElement)) {
      this.parts.leave();
    } else {
      this.enterTree();
    }
  }

  /** How it is, to be brought back another day (FR-56). */
  view() {
    return {
      open: this.isOpen,
      scroll: Math.round(this.tree.scrollTop),
      selected: this.selected,
      folders: this.entries.filter(({ path }) => this.open.has(path)).map(({ path }) => path),
    };
  }

  /** Goes back to how it was, with the focus left where it is. */
  restore({ open, scroll, selected, folders }) {
    this.open = new Set(folders);
    this.selected = this.entries.some(({ path }) => path === selected) ? selected : this.selected;
    $("manager").hidden = !open;
    $("manager-toggle").ariaExpanded = String(open);
    this.draw();
    this.tree.scrollTop = scroll;
  }

  /** Takes what the notes folder, called `root`, holds. */
  setEntries(root, entries) {
    this.root = root;
    this.entries = entries;
    $("manager-root").textContent = root;
    const at = this.rows.findIndex(({ path }) => path === this.selected);
    this.draw(true);
    // What was selected is gone: the row in its place is.
    if (this.selected !== null && !entries.some(({ path }) => path === this.selected)) {
      this.selected = this.rows[Math.min(at, this.rows.length - 1)]?.path ?? null;
      this.draw(true);
    }
  }

  /** Takes the tabs, as Rust sent them, and the one on screen. */
  setTabs(tabs, active) {
    if (active.path !== this.active) {
      this.active = active.path;
      this.selected = active.path ?? this.selected;
    }
    this.modified = new Set(tabs.filter((tab) => tab.path && tab.modified).map((tab) => tab.path));
    this.draw();
  }

  /** What the keys act on, or undefined while the focus is elsewhere. */
  get focused() {
    return document.activeElement === this.tree ? (this.row(this.selected) ?? null) : undefined;
  }

  get query() {
    return $("manager-search").value;
  }

  row(path) {
    return this.rows.find((row) => row.path === path);
  }

  /** Selects the row of `path`, with the folders that lead to it open. */
  select(path) {
    this.selected = path;
    if (path !== null) {
      for (const folder of leadingTo(path)) {
        this.open.add(folder);
      }
    }
    this.draw();
    this.nodes.get(path)?.scrollIntoView({ block: "nearest" });
  }

  flip(path) {
    const folders = this.query.trim() === "" ? this.open : this.flipped;
    if (!folders.delete(path)) {
      folders.add(path);
    }
    this.draw(true);
  }

  /** Opens a note, or opens or closes a folder. */
  enter(path) {
    const row = this.row(path);
    if (row?.folder) {
      this.flip(path);
    } else if (row) {
      this.parts.open(path);
    }
  }

  // Drawing

  /** Draws the rows again; when `sliding`, each goes to its new place in sight. */
  draw(sliding = false) {
    const { open, query, flipped, compare } = this;
    this.rows = rowsOf(this.entries, { open, query, flipped, compare });
    this.tree.classList.toggle("sliding", sliding);
    const places = this.places();
    const kept = new Set();
    for (const { row, top } of places) {
      kept.add(row.path);
      this.drawRow(row, top);
    }
    for (const [path, node] of this.nodes) {
      if (!kept.has(path)) {
        node.remove();
        this.nodes.delete(path);
      }
    }
    $("rows").style.height =
      `${(this.rows.length + (this.editing?.at === undefined ? 0 : 1)) * ROW}px`;
    $("manager-none").hidden = this.rows.length > 0 || query.trim() === "";
    const selected = this.nodes.get(this.selected);
    if (selected) {
      this.tree.setAttribute("aria-activedescendant", selected.id);
    } else {
      this.tree.removeAttribute("aria-activedescendant");
    }
    this.drawZone();
  }

  /** Where each row goes, with room for the name of something new. */
  places() {
    const { editing } = this;
    if (!editing || editing.path !== null) {
      return this.rows.map((row, index) => ({ row, top: index * ROW }));
    }
    const parent = this.rows.findIndex(({ path }) => path === editing.parent);
    editing.at = parent + 1;
    editing.node.style.top = `${editing.at * ROW}px`;
    this.indent(editing.node, parent < 0 ? 0 : this.rows[parent].depth + 1);
    return this.rows.map((row, index) => ({
      row,
      top: (index < editing.at ? index : index + 1) * ROW,
    }));
  }

  indent(node, depth) {
    node.style.paddingLeft = `${10 + depth * INDENT}px`;
  }

  drawRow(row, top) {
    let node = this.nodes.get(row.path);
    if (!node) {
      this.made += 1;
      node = document.createElement("div");
      node.role = "treeitem";
      node.id = `row-${this.made}`;
      node.innerHTML = `${SIGNS}<span class="name"></span><span class="unsaved" role="img"></span>`;
      node.style.top = `${top}px`;
      this.nodes.set(row.path, node);
      $("rows").append(node);
    }
    const { drag } = this;
    const lifted = drag?.lifted && drag.path === row.path;
    if (!lifted) {
      node.style.top = `${top}px`;
    }
    const mark = markOf(row, this.modified);
    const classes = {
      row: true,
      folder: row.folder,
      locked: row.locked,
      open: row.open,
      dim: row.dim,
      active: row.path === this.active,
      lifted,
      kin: drag?.lifted && !lifted && isWithin(row.path, drag.path),
      renaming: this.editing?.path === row.path,
      landing: node.classList.contains("landing"),
    };
    node.className = Object.keys(classes)
      .filter((name) => classes[name])
      .join(" ");
    node.dataset.path = row.path;
    // Its hint would cover where a drag is going.
    const name = row.locked ? `${row.name} (${this.t("private.name")})` : row.name;
    node.title = drag?.lifted ? "" : name;
    node.ariaSelected = String(row.path === this.selected);
    node.ariaLevel = String(row.depth + 1);
    if (row.folder) {
      node.ariaExpanded = String(row.open);
    }
    this.indent(node, row.depth);
    writeName(node.querySelector(".name"), row.name, row.match);
    const unsaved = node.querySelector(".unsaved");
    unsaved.className = `unsaved ${mark ?? ""}`;
    unsaved.hidden = mark === null;
    unsaved.ariaLabel =
      mark === "ring" ? this.t("manager.unsaved_inside") : this.t("tabs.modified");
  }

  /** The folder a drag would go to, highlighted as a whole. */
  drawZone() {
    const over = this.drag?.lifted ? this.drag.over : null;
    const zone = $("tree-zone");
    zone.classList.toggle("on", over !== null);
    if (over !== null) {
      const { from, count } = stretchOf(this.rows, over);
      const all = over === "";
      zone.style.top = `${all ? 0 : from * ROW}px`;
      zone.style.height = all ? "100%" : `${count * ROW}px`;
    }
  }

  // Typing a name

  /** Asks for the name of a new note or folder in `parent`, in its place. */
  startNew(parent, folder) {
    $("manager-search").value = "";
    this.flipped.clear();
    for (const path of parent === "" ? [] : [...leadingTo(parent), parent]) {
      this.open.add(path);
    }
    const node = document.createElement("div");
    node.className = "row new";
    $("rows").append(node);
    const label = folder ? this.t("manager.folder_name") : this.t("manager.note_name");
    this.startEditing({ parent, path: null, folder, node }, "", label);
  }

  startRename(path) {
    const row = this.row(path);
    if (row) {
      const editing = { parent: parentOf(path), path, folder: row.folder };
      this.startEditing(
        { ...editing, node: this.nodes.get(path) },
        row.name,
        this.t("manager.name"),
      );
    }
  }

  startEditing(editing, name, label) {
    this.stopEditing();
    const box = document.createElement("div");
    box.className = "naming";
    const input = document.createElement("input");
    input.type = "text";
    input.value = name;
    input.spellcheck = false;
    input.ariaLabel = label;
    const problem = document.createElement("p");
    problem.role = "alert";
    problem.hidden = true;
    box.append(input, problem);
    editing.node.append(box);
    this.editing = { ...editing, box, input, problem };
    this.draw(true);
    input.focus();
    input.select();
    editing.node.scrollIntoView({ block: "nearest" });
    input.addEventListener("input", () => {
      problem.hidden = true;
    });
    input.addEventListener("keydown", (event) => {
      event.stopPropagation();
      if (event.key === "Enter" && !event.isComposing) {
        event.preventDefault();
        this.confirm();
      } else if (event.key === "Escape") {
        event.preventDefault();
        this.stopEditing();
        this.tree.focus();
      }
    });
    input.addEventListener("blur", () => {
      // Another window took the focus, or a dialog about this name.
      if (document.hasFocus() && !this.parts.ask.open) {
        this.stopEditing();
      }
    });
  }

  confirm() {
    const { parent, path, folder, input } = this.editing;
    const name = input.value;
    if (name.trim() === "") {
      this.stopEditing();
      this.tree.focus();
    } else if (path === null) {
      this.request({ type: "create", parent, name, folder });
    } else {
      this.request({ type: "rename", path, name });
    }
  }

  stopEditing() {
    const { editing } = this;
    if (editing) {
      // First, since taking the field away blurs it.
      this.editing = null;
      (editing.path === null ? editing.node : editing.box).remove();
      this.draw(true);
    }
  }

  request(message) {
    this.asked = message;
    this.parts.send(message);
  }

  // What Rust answers

  created(path) {
    const { folder } = this.editing ?? {};
    this.stopEditing();
    this.selected = path;
    if (folder) {
      this.tree.focus();
    } else {
      this.parts.open(path);
    }
  }

  /** What was at `from` is at `to`. The tree that says so comes right after. */
  moved(from, to) {
    const renamed = this.editing !== null;
    this.stopEditing();
    if (from !== to) {
      const follow = (path) => moved(path, from, to);
      this.nodes.get(to)?.remove();
      this.nodes.delete(to);
      this.nodes = new Map([...this.nodes].map(([path, node]) => [follow(path), node]));
      this.open = new Set([...this.open].map(follow));
      this.flipped = new Set([...this.flipped].map(follow));
      for (const folder of leadingTo(to)) {
        this.open.add(folder);
      }
      this.entries = this.entries
        .filter(({ path }) => path !== to)
        .map((entry) => ({ ...entry, path: follow(entry.path) }));
    }
    this.selected = to;
    const { drag } = this;
    if (drag?.dropped) {
      drag.path = to;
      this.land();
    }
    if (renamed) {
      this.tree.focus();
    }
  }

  /** The name is taken: in the field when it is of something new, or in a dialog (FR-52). */
  taken(name, folder) {
    const { asked, editing } = this;
    if (asked.type === "create") {
      this.say(folder ? this.t("manager.folder_taken") : this.t("manager.note_taken"));
      return;
    }
    const parent = asked.type === "move" ? asked.parent : parentOf(asked.path);
    const place = parent === "" ? this.root : parent.split("/").at(-1);
    const question = takenQuestion(this.t, {
      name,
      folder,
      place,
      moving: asked.type === "move",
    });
    this.parts.ask.ask(question, (action) => {
      if (action === "replace") {
        this.parts.send({ ...asked, replace: true });
      } else if (editing) {
        editing.input.focus();
      } else {
        this.giveUp();
      }
    });
  }

  badName(why) {
    const texts = {
      empty: this.t("manager.name_empty"),
      hidden: this.t("manager.name_hidden"),
      slash: this.t("manager.name_slash"),
    };
    this.say(texts[why]);
  }

  refused(reason) {
    if (this.editing) {
      this.say(reason);
    } else {
      this.giveUp();
      this.parts.fail(this.t("manager.refused", { reason }));
    }
  }

  /** Says under the field what is wrong with the name. */
  say(text) {
    if (this.editing) {
      this.editing.problem.textContent = text;
      this.editing.problem.hidden = false;
      this.editing.input.focus();
    }
  }

  // What the menu and the keys ask for

  run(action, path) {
    const row = path === null ? null : this.row(path);
    const parent = homeFor(row);
    const actions = {
      new_note: () => this.startNew(parent, false),
      new_folder: () => this.startNew(parent, true),
      open: () => this.enter(path),
      rename: () => this.startRename(path),
      delete: () => this.askDelete(row),
      lock: () => this.parts.lock(row),
    };
    actions[action]();
  }

  askDelete(row) {
    if (!row) {
      return;
    }
    const question = deleteQuestion(this.t, row, contentsOf(this.entries, row.path));
    this.parts.ask.ask(question, (action) => {
      if (action) {
        this.parts.send({ type: "delete", path: row.path });
      }
    });
  }

  showMenu(path, at) {
    const row = path === null ? null : this.row(path);
    this.parts.menu.show(menuOf(this.t, row), at, (action) => this.run(action, path));
  }

  key(event) {
    if (event.ctrlKey || event.altKey || event.metaKey || this.editing) {
      return;
    }
    const { selected } = this;
    const keys = {
      ArrowDown: () => this.select(step(this.rows, selected, 1)),
      ArrowUp: () => this.select(step(this.rows, selected, -1)),
      Enter: () => this.enter(selected),
      F2: () => this.startRename(selected),
      Delete: () => this.askDelete(this.row(selected)),
      "/": () => $("manager-search").focus(),
      Escape: () => (this.query === "" ? this.parts.leave() : this.clearSearch()),
      ContextMenu: () => this.keyMenu(),
    };
    keys.j = keys.ArrowDown;
    keys.k = keys.ArrowUp;
    keys.a = () => this.run("new_note", selected);
    keys.d = () => this.run("new_folder", selected);
    keys.r = keys.F2;
    keys.D = keys.Delete;
    const key = event.shiftKey && event.key === "F10" ? "ContextMenu" : event.key;
    if (Object.hasOwn(keys, key)) {
      event.preventDefault();
      keys[key]();
    }
  }

  keyMenu() {
    const node = this.nodes.get(this.selected);
    node?.scrollIntoView({ block: "nearest" });
    const { left, bottom } = (node ?? this.tree).getBoundingClientRect();
    this.showMenu(node ? this.selected : null, { x: left + 20, y: bottom });
  }

  clearSearch() {
    $("manager-search").value = "";
    this.search();
  }

  search() {
    this.flipped.clear();
    this.draw();
    this.tree.scrollTop = 0;
  }

  // Dragging (FR-50)

  startDrag(event, path) {
    this.dragged = false;
    if (event.button === 0 && path !== null && !this.editing && !this.drag) {
      this.drag = {
        path,
        pointer: event.pointerId,
        x: event.clientX,
        y: event.clientY,
        over: null,
      };
    }
  }

  moveDrag(event) {
    const { drag } = this;
    if (!drag || drag.dropped || event.pointerId !== drag.pointer) {
      return;
    }
    drag.at = { x: event.clientX, y: event.clientY };
    if (!drag.lifted) {
      if (Math.hypot(drag.at.x - drag.x, drag.at.y - drag.y) < DRAG_SLACK) {
        return;
      }
      this.lift();
    }
    this.follow();
  }

  lift() {
    const { drag } = this;
    const node = this.nodes.get(drag.path);
    const { left, top, width } = node.getBoundingClientRect();
    this.dragged = true;
    drag.lifted = true;
    drag.node = node;
    // Fixed, so that the tree neither clips it nor carries it when it scrolls.
    Object.assign(node.style, { left: `${left}px`, top: `${top}px`, width: `${width}px` });
    this.tree.setPointerCapture(drag.pointer);
    this.draw();
    const frame = () => {
      if (this.drag === drag && !drag.dropped) {
        this.scrollAtEdges();
        requestAnimationFrame(frame);
      }
    };
    requestAnimationFrame(frame);
  }

  /** Takes the dragged entry to the pointer, and works out where it would go. */
  follow() {
    const { drag } = this;
    const { x, y } = drag.at;
    drag.node.style.transform = `translate(${x - drag.x}px, ${y - drag.y}px)`;
    const box = this.tree.getBoundingClientRect();
    const inside = x >= box.left && x < box.right && y >= box.top && y < box.bottom;
    const index = Math.floor((y - box.top + this.tree.scrollTop) / ROW);
    const over = inside ? targetOf(this.rows, drag.path, index) : null;
    if (over !== drag.over) {
      drag.over = over;
      this.drawZone();
      clearTimeout(drag.timer);
      if (over && !this.row(over).open) {
        drag.timer = setTimeout(() => this.flip(over), REST);
      }
    }
  }

  scrollAtEdges() {
    const { y } = this.drag.at;
    const { top, bottom } = this.tree.getBoundingClientRect();
    const by = y < top + EDGE ? -SCROLL : y > bottom - EDGE ? SCROLL : 0;
    if (by !== 0) {
      const before = this.tree.scrollTop;
      this.tree.scrollTop += by;
      if (this.tree.scrollTop !== before) {
        this.follow();
      }
    }
  }

  endDrag(event) {
    const { drag } = this;
    if (!drag || drag.dropped || event.pointerId !== drag.pointer) {
      return;
    }
    if (!drag.lifted) {
      this.drag = null;
      return;
    }
    clearTimeout(drag.timer);
    drag.dropped = true;
    const { path, over } = drag;
    if (over === null || over === parentOf(path)) {
      this.land();
    } else {
      this.drawZone();
      this.request({ type: "move", path, parent: over });
    }
  }

  /** What was dragged goes back to where it was. */
  giveUp() {
    if (this.drag?.lifted) {
      clearTimeout(this.drag.timer);
      this.land();
    }
  }

  /** The dragged entry slides from where it was let go to its place in the tree. */
  land() {
    const { node } = this.drag;
    const from = node.getBoundingClientRect();
    this.drag = null;
    node.classList.add("landing");
    Object.assign(node.style, { left: "", width: "", transform: "", transition: "none" });
    this.draw(true);
    const to = node.getBoundingClientRect();
    node.style.transform = `translate(${from.left - to.left}px, ${from.top - to.top}px)`;
    // Read, so that the slide starts from there.
    node.getBoundingClientRect();
    node.style.transition = "";
    node.style.transform = "";
    setTimeout(() => node.classList.remove("landing"), SETTLE);
  }

  // Listening

  /** The path of the row `event` is on, or null on the empty area. */
  pathAt(event) {
    return event.target.closest(".row:not(.new)")?.dataset.path ?? null;
  }

  listen() {
    const { tree } = this;
    tree.addEventListener("keydown", (event) => this.key(event));
    tree.addEventListener("click", (event) => {
      if (this.dragged || event.target.closest(".naming, .new")) {
        this.dragged = false;
        return;
      }
      const path = this.pathAt(event);
      if (path !== null) {
        this.selected = path;
        this.draw();
        this.enter(path);
      }
    });
    tree.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      if (this.drag || event.target.closest(".naming")) {
        return;
      }
      const path = this.pathAt(event);
      this.selected = path;
      this.draw();
      tree.focus();
      this.showMenu(path, { x: event.clientX, y: event.clientY });
    });
    tree.addEventListener("pointerdown", (event) => this.startDrag(event, this.pathAt(event)));
    tree.addEventListener("pointermove", (event) => this.moveDrag(event));
    tree.addEventListener("pointerup", (event) => this.endDrag(event));
    tree.addEventListener("pointercancel", () => this.giveUp());
    // Captured, so that it only ends the drag.
    document.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && this.drag?.lifted && !this.drag.dropped) {
          event.preventDefault();
          event.stopPropagation();
          this.giveUp();
        }
      },
      true,
    );
    const search = $("manager-search");
    search.addEventListener("input", () => this.search());
    search.addEventListener("keydown", (event) => {
      if (event.key === "ArrowDown" || (event.key === "Enter" && !event.isComposing)) {
        event.preventDefault();
        if (this.rows.length > 0) {
          this.selected = firstOf(this.rows);
          this.draw();
          tree.focus();
        }
      } else if (event.key === "Escape") {
        event.preventDefault();
        if (search.value === "") {
          tree.focus();
        } else {
          this.clearSearch();
        }
      }
    });
    $("manager-new-note").addEventListener("click", () => this.startNew("", false));
    $("manager-new-folder").addEventListener("click", () => this.startNew("", true));
  }
}
