// The lists the core gives in parts (Albums, Artists, Songs): as long as they are from the start, and read where they
// are looked at.

/** How many parts are kept: a few screens around the one that shows, and what was passed on the way. */
const KEPT = 24;

/**
 * A list of `length`, of which `ask` gives a part. What was read stays the same while it is near, so nothing that
 * shows is drawn again. Another order, or a change to the list, makes another one.
 */
export class Pages<T> {
  private readonly parts = new Map<number, T[]>();

  constructor(
    readonly length: number,
    private readonly ask: (offset: number, limit: number) => T[],
    private readonly size = 100,
  ) {}

  slice(start: number, end: number): T[] {
    const { size } = this;
    const last = Math.min(end, this.length);
    const found: T[] = [];
    for (let part = Math.floor(start / size); part * size < last; part++) {
      found.push(...this.part(part).slice(Math.max(0, start - part * size), last - part * size));
    }
    return found;
  }

  private part(at: number): T[] {
    const items = this.parts.get(at) ?? this.ask(at * this.size, this.size);
    // The one used last is at the end.
    this.parts.delete(at);
    this.parts.set(at, items);
    if (this.parts.size > KEPT) this.parts.delete(this.parts.keys().next().value!);
    return items;
  }
}
