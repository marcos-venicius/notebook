// The tab strip, adapted from csview: draws the tabs Rust sends and turns
// clicks, the middle button and drags into messages. The decisions are in
// ../lib/tabs.js.

import { tabMenuOf } from "../lib/menu.js";
import { cycle, landing } from "../lib/tabs.js";
import { LOCK } from "./icons.js";

/** How far a press may wobble and still be a click, in pixels. */
const DRAG_SLACK = 5;
/** As long as the slide in style.css, and a little over, in milliseconds. */
const DRAG_SETTLE = 170;

export class TabStrip {
  /**
   * @param {HTMLElement} strip
   * @param {(key: string) => string} t
   * @param {(message: object) => void} send message to Rust
   * @param {import("./menu.js").Menu} menu
   * @param {(tab: { path: string | null, locked: boolean }) => void} lock
   * @param {string} keys those that close the tab on screen
   */
  constructor(strip, t, send, menu, lock, keys) {
    this.strip = strip;
    this.t = t;
    this.send = send;
    this.menu = menu;
    this.lock = lock;
    this.keys = keys;
    this.list = [];
    this.active = 0;
    this.drag = null;
    this.dragged = false;
    this.listen();
  }

  /** Draws `list`, with the tab of id `active` on screen. */
  draw(list, active) {
    this.list = list;
    this.active = active;
    const close = this.t("tabs.close");
    this.strip.replaceChildren(
      ...list.map((tab) => {
        const node = document.createElement("div");
        node.className = "tab";
        node.role = "tab";
        node.ariaSelected = String(tab.id === active);
        node.title = tab.locked ? `${tab.name} (${this.t("private.name")})` : tab.name;
        const name = document.createElement("span");
        name.className = "tab-name";
        name.textContent = tab.name;
        const button = document.createElement("button");
        button.type = "button";
        button.className = tab.modified ? "tab-close modified" : "tab-close";
        button.title = tab.modified ? `${close} (${this.t("tabs.modified")})` : close;
        button.ariaLabel = button.title;
        node.append(name, button);
        if (tab.locked) {
          node.insertAdjacentHTML("afterbegin", LOCK);
        }
        return node;
      }),
    );
  }

  /** Shows the tab `delta` places after the one on screen, going round. */
  step(delta) {
    const at = this.list.findIndex(({ id }) => id === this.active);
    this.send({ type: "select_tab", id: this.list[cycle(at, this.list.length, delta)].id });
  }

  /** The place in the strip of what `event` is over, or -1. */
  at(event) {
    return [...this.strip.children].indexOf(event.target.closest(".tab"));
  }

  listen() {
    const { strip } = this;
    // The focus stays in the note.
    strip.addEventListener("mousedown", (event) => event.preventDefault());
    strip.addEventListener("click", (event) => {
      // The click that ends a drag is not a request to show the tab.
      const index = this.at(event);
      if (this.dragged || index < 0) {
        this.dragged = false;
        return;
      }
      const type = event.target.closest(".tab-close") ? "close_tab" : "select_tab";
      this.send({ type, id: this.list[index].id });
    });
    strip.addEventListener("contextmenu", (event) => {
      const index = this.at(event);
      const tab = this.list[index];
      if (tab) {
        const at = { x: event.clientX, y: event.clientY };
        this.menu.show(tabMenuOf(this.t, this.list, index, this.keys), at, (action) =>
          action === "lock"
            ? this.lock(tab)
            : this.send({ type: "close_tab", id: tab.id, which: action }),
        );
      }
    });
    strip.addEventListener("auxclick", (event) => {
      const index = this.at(event);
      if (event.button === 1 && index >= 0) {
        this.send({ type: "close_tab", id: this.list[index].id });
      }
    });
    strip.addEventListener("pointerdown", (event) => {
      const from = this.at(event);
      this.dragged = false;
      if (event.button === 0 && from >= 0 && !event.target.closest(".tab-close")) {
        const tab = strip.children[from];
        this.drag = { tab, from, x: event.clientX, pointer: event.pointerId };
      }
    });
    strip.addEventListener("pointermove", (event) => this.moveDrag(event));
    strip.addEventListener("pointerup", (event) => this.endDrag(event));
    strip.addEventListener("pointercancel", (event) => this.endDrag(event));
  }

  moveDrag(event) {
    const { drag, strip } = this;
    if (!drag || event.pointerId !== drag.pointer) {
      return;
    }
    if (!drag.slots) {
      if (Math.abs(event.clientX - drag.x) < DRAG_SLACK) {
        return;
      }
      this.dragged = true;
      drag.slots = [...strip.children].map((tab) => {
        const { left, width } = tab.getBoundingClientRect();
        return { left, width };
      });
      drag.tab.classList.add("dragging");
      strip.classList.add("sorting");
      // From here on the moves belong to the tab wherever the pointer goes.
      drag.tab.setPointerCapture(drag.pointer);
    }
    const { to, shifts, by } = landing(drag.slots, drag.from, event.clientX - drag.x);
    drag.to = to;
    [...strip.children].forEach((tab, index) => {
      tab.style.transform = `translateX(${index === drag.from ? by : shifts[index]}px)`;
    });
  }

  endDrag(event) {
    const { drag, strip } = this;
    if (!drag || event.pointerId !== drag.pointer) {
      return;
    }
    this.drag = null;
    if (!drag.slots) {
      return;
    }
    // Let go between two places, the tab slides the rest of the way into the
    // one it was over, then Rust is told and has the strip drawn again.
    const target = drag.slots[drag.to];
    const own = drag.slots[drag.from];
    const rest =
      drag.to > drag.from
        ? target.left + target.width - own.width - own.left
        : target.left - own.left;
    drag.tab.classList.add("settling");
    drag.tab.style.transform = `translateX(${rest}px)`;
    const { id } = this.list[drag.from];
    setTimeout(() => {
      strip.classList.remove("sorting");
      this.send({ type: "move_tab", id, to: drag.to });
    }, DRAG_SETTLE);
  }
}
