// The clock of the opening animation (ADR-0047), a script in the page itself so that the cover is in its
// first paint (scripts/opening.mjs puts it there, with TIMES from the design tokens). It reads the settings the page
// kept (`jf.settings`; none yet: the animation plays), and plays the cover unless Opening Animation or
// Animations is off. A click or a tap on the cover ends it, and reaches nothing under it; a key ends it and does what
// it does in the app. Nothing waits for it: Jellyfesh loads underneath, and its end is only an event.
// Test runs have none unless they ask for it (?e2e&opening).
(() => {
  const template = document.getElementById('opening');
  let cover = null;
  let going = false;
  let timers = [];

  function saved() {
    try {
      return JSON.parse(localStorage.getItem('jf.settings')) || {};
    } catch {
      return {};
    }
  }

  function end() {
    timers.forEach(clearTimeout);
    timers = [];
    removeEventListener('keydown', skip, true);
    cover?.remove();
    cover = null;
    dispatchEvent(new Event('jf-opening-end'));
  }

  function skip() {
    if (going) return;
    going = true;
    cover.classList.add('skip');
    timers.push(setTimeout(end, TIMES.skip));
  }

  /** A click or a tap: what follows the press, however long it is held, is not for what lies under. */
  function press() {
    const swallow = (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    addEventListener('click', swallow, { capture: true, once: true });
    addEventListener('pointerup', () => setTimeout(() => removeEventListener('click', swallow, true), 400), { once: true });
    skip();
  }

  function play() {
    if (cover) end();
    const { appearance, reduce_effects } = saved();
    const matches = (query) => matchMedia(query).matches;
    const still = reduce_effects === true || matches('(prefers-reduced-motion: reduce)');
    cover = template.content.firstElementChild.cloneNode(true);
    cover.classList.toggle('dark', appearance === 'dark' || (appearance !== 'light' && matches('(prefers-color-scheme: dark)')));
    cover.classList.toggle('still', still);
    going = false;
    document.body.append(cover);
    cover.addEventListener('pointerdown', press);
    addEventListener('keydown', skip, true);
    // As it goes, a click is for the window that shows through.
    timers.push(
      setTimeout(
        () => {
          going = true;
          cover.style.pointerEvents = 'none';
        },
        still ? TIMES.still : TIMES.leave,
      ),
      setTimeout(end, still ? TIMES.stillEnd : TIMES.total),
    );
  }

  window.jfOpening = { play, playing: () => cover !== null };
  const query = new URLSearchParams(location.search);
  const { opening_animation, animations } = saved();
  if (opening_animation !== false && animations !== 'off' && (!query.has('e2e') || query.has('opening'))) play();
})();
