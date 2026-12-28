// A menu over the page, opened by a right click or the keyboard. What it
// offers and where it goes is in ../lib/menu.js.

import { placed } from "../lib/menu.js";

const $ = (id) => document.getElementById(id);

export class Menu {
  constructor() {
    this.element = $("menu");
    this.run = null;
    this.returnTo = null;
    this.element.addEventListener("click", (event) => {
      const item = event.target.closest("button:enabled");
      if (item) {
        this.choose(item.value);
      }
    });
    this.element.addEventListener("pointermove", (event) => {
      event.target.closest("button:enabled")?.focus();
    });
    document.addEventListener(
      "pointerdown",
      (event) => {
        if (this.open && !this.element.contains(event.target)) {
          this.hide();
        }
      },
      true,
    );
    window.addEventListener("blur", () => this.hide());
    window.addEventListener("resize", () => this.hide());
    // Captured, so that nothing under the menu sees them first.
    document.addEventListener("keydown", (event) => this.open && this.key(event), true);
  }

  get open() {
    return !this.element.hidden;
  }

  /**
   * @param {{ label: string, action: string, keys: string, disabled?: boolean }[][]} groups
   * @param {{ x: number, y: number }} at
   * @param {(action: string) => void} run does what is chosen
   */
  show(groups, { x, y }, run) {
    this.returnTo = this.open ? this.returnTo : document.activeElement;
    this.run = run;
    const parts = groups.map((group) => group.map((item) => this.item(item)));
    const rule = () => document.createElement("hr");
    this.element.replaceChildren(
      ...parts.flatMap((group, index) => (index === 0 ? group : [rule(), ...group])),
    );
    this.element.hidden = false;
    const { offsetWidth, offsetHeight, style } = this.element;
    style.left = `${placed(x, offsetWidth, window.innerWidth)}px`;
    style.top = `${placed(y, offsetHeight, window.innerHeight)}px`;
    this.element.querySelector("button:enabled")?.focus();
  }

  item({ label, action, keys, disabled = false }) {
    const item = document.createElement("button");
    item.type = "button";
    item.className = "menu-item";
    item.role = "menuitem";
    item.value = action;
    item.disabled = disabled;
    const name = document.createElement("span");
    name.textContent = label;
    const hint = document.createElement("span");
    hint.className = "hint";
    hint.textContent = keys;
    item.append(name, hint);
    return item;
  }

  hide() {
    if (this.open) {
      this.element.hidden = true;
      this.returnTo?.focus();
    }
  }

  choose(action) {
    this.hide();
    this.run(action);
  }

  key(event) {
    const items = [...this.element.querySelectorAll("button:enabled")];
    const at = items.indexOf(document.activeElement);
    const go = {
      ArrowDown: () => items[(at + 1) % items.length]?.focus(),
      ArrowUp: () => items.at(at - 1)?.focus(),
      Enter: () => items[at] && this.choose(items[at].value),
      Escape: () => this.hide(),
    }[event.key];
    event.preventDefault();
    event.stopPropagation();
    go?.();
  }
}
