// The tab strip's decisions, apart from the DOM so that they can be tested.

/**
 * Where a dragged tab lands: its new place in the strip.
 *
 * `slots` is every tab as drawn when the drag began, `{ left, width }` in
 * order; `from` is the tab dragged and `by` how far the pointer carried it.
 * A neighbour is passed once the dragged tab's leading edge is over its
 * middle. The leading edge, not the middle: held inside the strip, the
 * dragged tab's middle could never pass the middle of the first or the last
 * tab, and those would be places nothing could be dragged to.
 *
 * @returns {{ to: number, shifts: number[], by: number }} the landing place,
 *   how far each tab slides to open the gap, and `by` held inside the strip
 */
export function landing(slots, from, by) {
  const own = slots[from];
  const first = slots[0];
  const last = slots.at(-1);
  const held = Math.min(
    Math.max(by, first.left - own.left),
    last.left + last.width - own.left - own.width,
  );
  const leading = own.left + held;
  const trailing = leading + own.width;
  let to = from;
  const shifts = slots.map((slot, index) => {
    const middle = slot.left + slot.width / 2;
    if (index < from && leading < middle) {
      to -= 1;
      return own.width;
    }
    if (index > from && trailing > middle) {
      to += 1;
      return -own.width;
    }
    return 0;
  });
  return { to, shifts, by: held };
}

/** The tab `delta` places from `index`, going round at either end. */
export function cycle(index, count, delta) {
  return (((index + delta) % count) + count) % count;
}
