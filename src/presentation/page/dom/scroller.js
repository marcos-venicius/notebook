// Scrolls a box by code, adapted from csview: by the wheel, by keys and by a
// thin bar shown over it while the pointer is there, which can be dragged. The
// box is overflow: hidden: WebKitGTK gives one the user can scroll a layer of
// its own, where it draws text heavier than in the rest of the page.

import { glide, scrollKeyDelta, thumb, topFromThumb, wheelPixels } from "../lib/scrolling.js";

/** The bar's width and its gap from the box's edge, in pixels. */
const WIDTH = 6;
const GAP = 3;

/**
 * Makes `element` scroll by code.
 * @param {HTMLElement} element
 * @param {{ keys?: HTMLElement, isOn?: () => boolean }} options `keys` is what
 *   has the keyboard while the keys are for scrolling, if ever; `isOn` says
 *   whether it is to scroll now
 */
export function scroller(element, { keys, isOn = () => true } = {}) {
  const bar = document.createElement("div");
  bar.className = "scroller-thumb";
  bar.hidden = true;
  document.body.append(bar);
  let dragging = null;
  /** Where the wheel is taking it, and where it was left on the way. */
  let goal = null;
  let last = 0;

  const draw = () => {
    const box = element.getBoundingClientRect();
    const { scrollTop, scrollHeight, clientHeight } = element;
    const place = thumb(scrollTop, scrollHeight, clientHeight, box.height - 2 * GAP);
    bar.hidden = !place || box.height === 0 || !isOn();
    if (!bar.hidden) {
      bar.style.top = `${box.top + GAP + place.position}px`;
      bar.style.left = `${box.right - WIDTH - GAP}px`;
      bar.style.height = `${place.size}px`;
    }
  };
  const step = () => {
    // Something else scrolled it since: the way left is the same.
    goal += element.scrollTop - last;
    const before = element.scrollTop;
    element.scrollTop = glide(before, goal);
    last = element.scrollTop;
    if (last === before) {
      goal = null;
    } else {
      requestAnimationFrame(step);
    }
  };

  element.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      if (!isOn()) {
        return;
      }
      const isStill = goal === null;
      if (isStill) {
        last = element.scrollTop;
      }
      const most = element.scrollHeight - element.clientHeight;
      const to = (goal ?? last) + wheelPixels(event, element.clientHeight);
      goal = Math.round(Math.min(most, Math.max(0, to)));
      if (isStill) {
        requestAnimationFrame(step);
      }
    },
    { passive: false },
  );
  keys?.addEventListener("keydown", (event) => {
    const isTyping = event.target.matches("input");
    if (event.ctrlKey || event.altKey || event.shiftKey || isTyping) {
      return;
    }
    const delta = scrollKeyDelta(event.key, element.clientHeight);
    if (delta !== null && element.scrollHeight > element.clientHeight) {
      event.preventDefault();
      element.scrollTop += Math.max(-element.scrollHeight, Math.min(element.scrollHeight, delta));
    }
  });
  const drawAgain = () => {
    if (!bar.hidden) {
      draw();
    }
  };
  element.addEventListener("scroll", drawAgain);
  // Also when it is hidden, which leaves no pointer to go out of it.
  new ResizeObserver(drawAgain).observe(element);
  element.addEventListener("mousemove", draw);
  const leave = ({ relatedTarget }) => {
    if (!dragging && relatedTarget !== bar && !element.contains(relatedTarget)) {
      bar.hidden = true;
    }
  };
  element.addEventListener("mouseleave", leave);
  bar.addEventListener("mouseleave", leave);
  bar.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    bar.setPointerCapture(event.pointerId);
    const start = bar.offsetTop - element.getBoundingClientRect().top - GAP;
    dragging = { y: event.clientY, start };
    bar.classList.add("dragging");
  });
  bar.addEventListener("pointermove", ({ clientY }) => {
    if (dragging) {
      const track = element.getBoundingClientRect().height - 2 * GAP;
      const position = dragging.start + clientY - dragging.y;
      element.scrollTop = topFromThumb(position, element.scrollHeight, element.clientHeight, track);
    }
  });
  const release = () => {
    dragging = null;
    bar.classList.remove("dragging");
  };
  bar.addEventListener("pointerup", release);
  bar.addEventListener("pointercancel", release);
}
