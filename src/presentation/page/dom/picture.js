// An image on screen (FR-83), in place of its Markdown or after it.

import { canBring, sourceOf } from "../lib/images.js";
import { WidgetType } from "../vendor/codemirror.js";

/** The note's text at 100%, in pixels, which the size of an image goes by. */
const SIZE = 18;

/** How large each image seen is, in pixels, so that it has its place at once when drawn again. */
const sizes = new Map();

export class Picture extends WidgetType {
  /**
   * @param {{ name: string, address: string, near?: boolean }} look what the
   *   note says, and whether the caret is there
   * @param {string} folder the note's
   * @param {(key: string) => string} t
   */
  constructor({ name, address, near = false }, folder, t) {
    super();
    this.name = name;
    this.address = address;
    this.near = near;
    this.t = t;
    this.source = sourceOf(folder, address);
  }

  eq(other) {
    return (
      other.name === this.name &&
      other.address === this.address &&
      other.near === this.near &&
      other.source === this.source
    );
  }

  toDOM(view) {
    const box = document.createElement("span");
    box.className = "picture";
    box.classList.toggle("near", this.near);
    if (this.source === null) {
      this.lack(box);
      this.offer(box, view, false);
      return box;
    }
    const image = document.createElement("img");
    image.alt = this.name;
    image.draggable = false;
    const size = () => {
      const { width, height } = sizes.get(this.source);
      image.style.width = `${width / SIZE}em`;
      image.style.aspectRatio = `${width} / ${height}`;
    };
    if (sizes.has(this.source)) {
      size();
    }
    image.addEventListener("load", () => {
      // An SVG may have no size of its own.
      const { naturalWidth: width, naturalHeight: height } = image;
      if (width > 0 && height > 0) {
        sizes.set(this.source, { width, height });
        size();
        // Too low to have the button in it.
        box.classList.toggle("low", height < 64);
      }
      this.offer(box, view, true);
      view.requestMeasure();
    });
    if (!view.state.readOnly) {
      image.addEventListener("mousedown", (event) => {
        // The caret stays where it is, and Ctrl still opens a link.
        if (event.button === 0 && !event.ctrlKey) {
          event.preventDefault();
          image.dispatchEvent(new CustomEvent("view", { bubbles: true }));
        }
      });
    }
    image.addEventListener("error", () => {
      this.lack(box);
      view.requestMeasure();
    });
    // The site is not told where it was asked from.
    image.referrerPolicy = "no-referrer";
    image.src = this.source;
    box.append(image);
    return box;
  }

  /** Says in `box` which image is not there to show. */
  lack(box) {
    box.classList.add("lacking");
    const name = document.createElement("span");
    name.textContent = this.name;
    const address = document.createElement("span");
    address.className = "address";
    address.textContent = this.address;
    box.replaceChildren(name, address);
  }

  /** Puts in `box` the button that brings the image to Notebook, when it can be (FR-87). */
  offer(box, view, shows) {
    if (view.state.readOnly || !canBring(this.address, shows)) {
      return;
    }
    const button = document.createElement("button");
    button.type = "button";
    button.className = "secondary bring";
    button.tabIndex = -1;
    button.textContent = this.t("image.bring");
    // The note keeps the focus, and the caret where it is.
    button.addEventListener("mousedown", (event) => {
      event.preventDefault();
      if (event.button === 0) {
        const detail = { address: this.address, at: view.posAtDOM(box) };
        box.dispatchEvent(new CustomEvent("bring", { bubbles: true, detail }));
      }
    });
    box.append(button);
  }

  ignoreEvent({ target, type, button, ctrlKey }) {
    const isClick = /^(mouse|pointer|click)/.test(type) && button === 0 && !ctrlKey;
    return target instanceof Element && target.closest(isClick ? ".bring, img" : ".bring") !== null;
  }
}
