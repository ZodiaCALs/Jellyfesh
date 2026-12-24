// Jellyfesh v0.1.1 "Refrain" promo, part 1: the opening. Five notes, five ribbons; one line; the
// name and the release.
(() => {
  'use strict';
  const { E, seg, el, $, show, setStyle } = K;
  const at = K.at;

  K.define('open', (node, S, End, beat) => {
    const line = K.type(node, ['Every song has a part', 'you come back to.'], { size: 100, x: 150, y: 190, w: 1300, align: 'left', lh: 1.14 });
    const title = el('<div class="name-card"><img class="nc-icon" src="/website/assets/icon-ice.svg" alt=""><div class="nc-text"></div></div>');
    node.appendChild(title);
    const name = K.type(title, 'Jellyfesh', { size: 168, y: 392, w: 1700, x: 110 });
    const release = K.type(title, 'Refrain · Version 0.1.1', { size: 52, weight: 400, y: 612, w: 1700, x: 110, cls: 'sub' });
    const icon = $(title, '.nc-icon');
    return {
      render(t) {
        K.say(line, t, at(2, 0) - 0.1, at(4, 0.6), { step: 0.09, d: 1.0 });
        K.say(name, t, at(4, 1), at(6, 0) - 0.12, { d: 1.1 });
        K.say(release, t, at(5, 0) - 0.1, at(6, 0) - 0.12, { step: 0.07 });
        const p = E.arrive(seg(t, at(4, 0.6), at(4, 0.6) + 1.1));
        const q = E.leave(seg(t, at(6) - 0.52, at(6) - 0.12));
        const o = K.span(t, at(4, 0.6), at(6) - 0.12, 0.5);
        show(icon, o > 0.002);
        setStyle(icon, 'opacity', o.toFixed(3));
        setStyle(icon, 'transform', `translate3d(0, ${((1 - p) * 40 - 18 * q).toFixed(2)}px, 0) scale(${(0.86 + 0.14 * p).toFixed(4)})`);
      },
      tail: 0.1,
    };
  });
})();
