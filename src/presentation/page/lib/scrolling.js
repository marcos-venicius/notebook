// Scrolling by code (dom/scroller.js), without the DOM; adapted from csview.
// WebKitGTK draws text the user can scroll heavier than the rest of the page,
// so nothing on the page is scrollable by WebKit itself.

/** How far an arrow key moves, and a line of a wheel that counts in lines, in pixels. */
export const STEP = 40;
/** The smallest the bar's thumb gets, in pixels. */
export const MIN_THUMB = 24;
/** The part of what is left that each frame of a wheel's turn scrolls. */
const EASE = 0.3;

/** How many pixels a wheel event moves what it scrolls, `page` pixels high, from its delta and unit. */
export function wheelPixels({ deltaY, deltaMode }, page) {
  return deltaY * [1, STEP, page][deltaMode];
}

/** Where a box at `top`, on its way to `goal`, is in the next frame: a whole pixel at least. */
export function glide(top, goal) {
  const left = goal - top;
  return top + Math.sign(left) * Math.ceil(Math.abs(left) * EASE);
}

/**
 * How far a key scrolls a box `page` pixels high: an arrow a step, PgUp and
 * PgDn a page but a step, Home and End all the way; null for any other key.
 * @param {string} key
 * @param {number} page
 */
export function scrollKeyDelta(key, page) {
  const most = Math.max(page - STEP, STEP);
  return (
    {
      ArrowDown: STEP,
      ArrowUp: -STEP,
      PageDown: most,
      PageUp: -most,
      End: Number.POSITIVE_INFINITY,
      Home: Number.NEGATIVE_INFINITY,
    }[key] ?? null
  );
}

/**
 * Where to scroll a box `height` pixels high, now at `scroll`, for what goes
 * from `top` to `bottom` in it to show, `margin` pixels clear of its edges. What
 * is at `start` or over it, where the text starts, is shown with all there is above.
 */
export function scrollToShow({ top, bottom }, { scroll, height, margin, start }) {
  if (top <= start) {
    return 0;
  }
  const least = Math.max(scroll, bottom + margin - height);
  return Math.max(0, Math.min(least, top - margin));
}

/** The thumb's size and place on a track `track` pixels long, or null when all of `total` shows. */
export function thumb(top, total, visible, track) {
  if (total <= visible) {
    return null;
  }
  const size = Math.min(track, Math.max(MIN_THUMB, (track * visible) / total));
  return { size, position: ((track - size) * top) / (total - visible) };
}

/** The scroll that puts the thumb at `position` pixels down the track. */
export function topFromThumb(position, total, visible, track) {
  const bar = thumb(0, total, visible, track);
  if (!bar || bar.size === track) {
    return 0;
  }
  return Math.min(Math.max(position / (track - bar.size), 0), 1) * (total - visible);
}
