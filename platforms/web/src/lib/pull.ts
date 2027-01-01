// What a finger pulls down by its heading on a phone (a sheet, the lyrics' look): it follows the finger, and let
// go far enough down, or while it goes there quickly, it closes; else it comes back up (src/lib/motion.ts).

import { letsGo } from './motion';

/** Whether the window is a phone's, as the styles have it. */
export function onPhone(): boolean {
  return matchMedia('(max-width: 760px)').matches;
}

/**
 * On a heading: pulls what `of` answers, which gets `.pulled` and `--pulled` (px) meanwhile, and calls `close`
 * when it is let go for good.
 */
export function pulls(heading: HTMLElement, { of, close }: { of: () => HTMLElement | undefined; close: () => void }) {
  let pull: { from: number; at: number; then: number; speed: number; far: number } | null = null;

  const grab = (event: PointerEvent) => {
    if (event.pointerType === 'mouse' || !event.isPrimary || !onPhone() || (event.target as Element).closest('button')) return;
    heading.setPointerCapture(event.pointerId);
    pull = { from: event.clientY, at: event.clientY, then: event.timeStamp, speed: 0, far: 0 };
    of()?.classList.add('pulled');
  };
  const follow = (event: PointerEvent) => {
    if (!pull) return;
    const passed = event.timeStamp - pull.then;
    if (passed > 0) pull = { ...pull, at: event.clientY, then: event.timeStamp, speed: (event.clientY - pull.at) / passed };
    pull.far = Math.max(0, event.clientY - pull.from);
    of()?.style.setProperty('--pulled', `${pull.far}px`);
  };
  const release = (event: PointerEvent) => {
    const pulled = of();
    if (!pull || !pulled) return;
    const goes = event.type === 'pointerup' && letsGo(pull.far, pulled.offsetHeight, pull.speed, event.timeStamp - pull.then);
    pull = null;
    // One that goes does so from where the finger left it.
    if (goes) {
      close();
      return;
    }
    pulled.classList.remove('pulled');
    pulled.style.removeProperty('--pulled');
  };
  heading.addEventListener('pointerdown', grab);
  heading.addEventListener('pointermove', follow);
  heading.addEventListener('pointerup', release);
  heading.addEventListener('pointercancel', release);
}
