// An image seen over the whole window (FR-89): how large it is, and where.

import { scaleOf } from "./zoom.js";

/** How many times larger than it first shows an image can get. */
const MOST = 20;

/** Clear of the edges of the window, in pixels, when an image first shows. */
const MARGIN = 32;

/**
 * @typedef {{ width: number, height: number }} Size in pixels
 * @typedef {{ scale: number, x: number, y: number }} Sight how many times its
 *   size an image is, and how far its middle is from that of the window
 */

/** How many times its size `image` is so that all of it is in `stage`: its own size, at most. */
const fit = (image, stage) =>
  Math.min(1, (stage.width - 2 * MARGIN) / image.width, (stage.height - 2 * MARGIN) / image.height);

/** How `image` first shows: whole, in the middle. */
export const whole = (image, stage) => ({ scale: fit(image, stage), x: 0, y: 0 });

/** `sight`, with no more of the image out of the window than there has to be. */
function kept({ scale, x, y }, image, stage) {
  const within = (place, size, room) => {
    const most = Math.max(0, (size * scale - room) / 2);
    return Math.min(most, Math.max(-most, place));
  };
  return {
    scale,
    x: within(x, image.width, stage.width),
    y: within(y, image.height, stage.height),
  };
}

/**
 * The sight `steps` of zoom nearer, or farther when negative, with what is
 * under `point`, counted from the middle of the window, staying there.
 */
export function zoomed(sight, image, stage, steps, point) {
  const least = fit(image, stage);
  const scale = Math.min(least * MOST, Math.max(least, sight.scale * scaleOf(steps)));
  const times = scale / sight.scale;
  const x = point.x - (point.x - sight.x) * times;
  const y = point.y - (point.y - sight.y) * times;
  return kept({ scale, x, y }, image, stage);
}

/** The sight after the image is dragged by `x` and `y`. */
export const dragged = (sight, image, stage, x, y) =>
  kept({ scale: sight.scale, x: sight.x + x, y: sight.y + y }, image, stage);
