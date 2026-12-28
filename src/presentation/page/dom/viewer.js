// An image over the whole window, on a dark backdrop (FR-89). The wheel zooms
// it and dragging moves it: what each makes of it is in ../lib/viewer.js.

import { dragged, whole, zoomed } from "../lib/viewer.js";
import { wheelSteps } from "../lib/zoom.js";
import { Modal } from "./modal.js";

const $ = (id) => document.getElementById(id);

export class Viewer extends Modal {
  constructor() {
    super("viewer");
    this.image = $("viewer-image");
    this.size = null;
    this.sight = null;
    /** The wheel left over from the last turn. */
    this.rest = 0;
    this.element.addEventListener("wheel", (event) => this.turned(event), { passive: false });
    this.image.addEventListener("pointerdown", (event) => {
      if (event.button === 0) {
        this.image.setPointerCapture(event.pointerId);
      }
    });
    this.image.addEventListener("pointermove", (event) => {
      if (this.image.hasPointerCapture(event.pointerId)) {
        const { movementX, movementY } = event;
        this.see(dragged(this.sight, this.size, this.stage, movementX, movementY));
      }
    });
    window.addEventListener("resize", () => {
      if (this.open) {
        this.see(whole(this.size, this.stage));
      }
    });
  }

  get stage() {
    return { width: window.innerWidth, height: window.innerHeight };
  }

  /** Shows the image that `shown`, one of a note, is. */
  view(shown) {
    const { naturalWidth: width, naturalHeight: height } = shown;
    this.size = { width, height };
    this.image.referrerPolicy = shown.referrerPolicy;
    this.image.alt = shown.alt;
    this.image.src = shown.src;
    this.rest = 0;
    this.see(whole(this.size, this.stage));
    this.show();
  }

  see(sight) {
    this.sight = sight;
    const { scale, x, y } = sight;
    // Its real size, and not a transform, which would show it blurred.
    Object.assign(this.image.style, {
      width: `${this.size.width * scale}px`,
      height: `${this.size.height * scale}px`,
      left: `calc(50% + ${x}px)`,
      top: `calc(50% + ${y}px)`,
    });
    this.image.classList.toggle("near", scale > whole(this.size, this.stage).scale);
  }

  turned(event) {
    event.preventDefault();
    const { steps, rest } = wheelSteps(this.rest, event);
    this.rest = rest;
    const { width, height } = this.stage;
    const point = { x: event.clientX - width / 2, y: event.clientY - height / 2 };
    this.see(zoomed(this.sight, this.size, this.stage, steps, point));
  }

  hide() {
    super.hide();
    this.image.removeAttribute("src");
  }
}
