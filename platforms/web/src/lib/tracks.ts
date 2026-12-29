// The tracks of segmented controls and tabs (controls.css): where their options do not fit, the
// track scrolls sideways instead of wrapping, and the chosen option is brought into view.

/** Where a track scrolls to so that the option from `left`, `width` wide, is in its middle. */
export function middleOf(track: { clientWidth: number; scrollWidth: number }, left: number, width: number): number {
  const end = Math.max(0, track.scrollWidth - track.clientWidth);
  return Math.min(end, Math.max(0, left - (track.clientWidth - width) / 2));
}

/** On a track: keeps its chosen option (`.on`) in view, also when `chosen` changes. */
export function chosenInView(track: HTMLElement, _chosen: unknown) {
  // After the page has drawn the new choice.
  const show = () =>
    queueMicrotask(() => {
      const on = track.querySelector<HTMLElement>(':scope > .on');
      if (on) track.scrollLeft = middleOf(track, on.offsetLeft, on.offsetWidth);
    });
  show();
  return { update: show };
}
