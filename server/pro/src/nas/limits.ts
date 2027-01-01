// The rate limits that Cloudflare keeps for a Worker, in memory (ADR-0058 §1): so many requests per
// address and period. A restart forgets them; what guards passwords is in the database.

/** The same numbers as wrangler.jsonc has. */
export const APP_LIMIT = { limit: 20, period: 60 };
export const ADMIN_LIMIT = { limit: 120, period: 60 };

/** When so many addresses are known, those whose period is over are forgotten. */
const MANY = 10_000;

export class Limit {
  private readonly seen = new Map<string, { count: number; until: number }>();

  constructor(
    private readonly most: { limit: number; period: number },
    private readonly now: () => number = Date.now,
  ) {}

  async limit({ key }: { key: string }): Promise<{ success: boolean }> {
    const now = this.now();
    if (this.seen.size >= MANY) for (const [known, { until }] of this.seen) if (until <= now) this.seen.delete(known);
    const entry = this.seen.get(key);
    if (!entry || entry.until <= now) {
      this.seen.set(key, { count: 1, until: now + this.most.period * 1000 });
      return { success: true };
    }
    entry.count++;
    return { success: entry.count <= this.most.limit };
  }
}
