// The opening animation (ADR-0047) as the app sees it: whether its cover is over the window, and Play for
// the switch in Settings › Appearance. The page itself draws it, before the app is there
// (src/opening/start.js); what opens by itself (the guides, the offer to sign in) waits for its end,
// because a dialog would lie over it.

/** What start.js leaves for the app; absent where the page has no cover (the unit tests). */
interface Clock {
  play(): void;
  playing(): boolean;
}

const clock = (globalThis as { jfOpening?: Clock }).jfOpening;

class Opening {
  /** The cover is there. */
  playing = $state(clock?.playing() ?? false);

  constructor() {
    if (clock) addEventListener('jf-opening-end', () => (this.playing = false));
  }

  /** Plays it now, over the window: the person turned it on and sees what it is. */
  play() {
    clock?.play();
    this.playing = clock?.playing() ?? false;
  }
}

export const opening = new Opening();
