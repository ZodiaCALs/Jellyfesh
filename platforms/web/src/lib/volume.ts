// The volume's steps: Ctrl+↑ and Ctrl+↓ (docs/ui.md, "Keyboard") and scrolling over the player
// bar's folded volume button (docs/ui.md, "Room for the title") move it by the same step.

/** One step of the volume, 5 %. */
export const VOLUME_STEP = 0.05;

/** Wheel travel per step: one notch of a mouse wheel (100 px in Chromium and Firefox). */
const WHEEL_STEP_PX = 100;

/**
 * Wheel travel as volume steps: scrolling up raises the volume, down lowers it. Travel short of a
 * step carries over to the next event (`carry`), so a trackpad's small deltas add up. `deltaMode`
 * is the event's (0 pixels, 1 lines, 2 pages).
 */
export function wheelSteps(carry: number, deltaY: number, deltaMode: number): { steps: number; carry: number } {
  const px = deltaMode === 1 ? deltaY * 16 : deltaMode === 2 ? deltaY * 800 : deltaY;
  const total = carry - px;
  const steps = Math.trunc(total / WHEEL_STEP_PX);
  return { steps, carry: total - steps * WHEEL_STEP_PX };
}
