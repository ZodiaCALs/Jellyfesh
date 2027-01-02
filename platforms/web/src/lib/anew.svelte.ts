// For what takes the place of something else (`{#key}`, or an `{#each}` of one): a key that is another one every
// time. Svelte keeps a block in the page until it has gone, and gives that very block back when its key comes again
// meanwhile (Next and Previous one after the other, a page opened and Back at once): all at once in its place,
// however far it had got, and without its `out:` the next time. What comes is to come, whatever was there before.

/** What `what` answers, in an object of its own for each time it answers something else. */
export function anew<T>(what: () => T): { readonly shown: { readonly is: T } } {
  // (In two steps: `what` may read more than it answers, and the same answer again is no change.)
  const now = $derived.by(what);
  const shown = $derived({ is: now });
  return {
    get shown() {
      return shown;
    },
  };
}
