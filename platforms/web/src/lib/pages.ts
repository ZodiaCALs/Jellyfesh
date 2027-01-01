// A long list shown a page at a time, for the lists the core gives in parts (Albums, Artists, Songs).

/**
 * Reads a list as far as it is shown. As more of it comes into view only what follows is read, and the
 * items there are stay the same ones, so nothing that shows is drawn again.
 */
export class Pages<T> {
  private items: T[] = [];
  /** How far it was read. */
  private read = 0;
  private list = '';

  constructor(private readonly ask: (offset: number, limit: number) => T[]) {}

  /** The first `count` items of `list`: what orders and changes it, by name. Another list is read from
   *  its start. */
  first(count: number, list: string): T[] {
    if (list !== this.list || count < this.read) {
      this.items = this.ask(0, count);
    } else if (count > this.read) {
      const more = this.ask(this.read, count - this.read);
      if (more.length > 0) this.items = [...this.items, ...more];
    }
    this.list = list;
    this.read = count;
    return this.items;
  }
}
