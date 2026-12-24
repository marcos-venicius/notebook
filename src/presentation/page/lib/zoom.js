// The zoom of a note (FR-35), counted in steps from 100%, so that as many
// steps back lead to it again. The wheel is as in csview.

/** How much bigger each step is than the one before. */
const STEP = 1.1;

/** Pixels of wheel that make one step: about one notch of a mouse wheel. */
export const WHEEL_STEP = 50;

/** How many times its size at 100% everything has `steps` away. */
export const scaleOf = (steps) => STEP ** steps;

/** The percentage the status line shows. Very far out, it is still not 0. */
export function percentOf(steps) {
  return Math.max(1, Math.round(scaleOf(steps) * 100));
}

/**
 * How many steps a turn of the wheel makes, and what is left of it for the
 * next one. A wheel that counts in lines or pages makes a step at each turn;
 * one that counts in pixels, as a touchpad does, once it has gone
 * {@link WHEEL_STEP} pixels one way. Up is positive.
 * @param {number} rest the pixels left over
 * @param {{ deltaY: number, deltaMode: number }} event
 */
export function wheelSteps(rest, { deltaY, deltaMode }) {
  const total = deltaMode === 0 ? rest + deltaY : Math.sign(deltaY) * WHEEL_STEP;
  return Math.abs(total) < WHEEL_STEP
    ? { steps: 0, rest: total }
    : { steps: -Math.sign(total), rest: 0 };
}

/** How long going from one zoom to another takes, in milliseconds. */
export const GLIDE = 160;

/**
 * The scale `passed` milliseconds after leaving `from` for `to`: fast at
 * first, then slower, and by the same proportion however close or far.
 */
export function scaleAt(from, to, passed) {
  const left = 1 - Math.min(1, passed / GLIDE);
  return to * (from / to) ** (left ** 3);
}
