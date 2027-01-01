// The daily clean-up, which a cron trigger starts on Cloudflare (ADR-0058 §1).

const DAY_MS = 86_400_000;
/** 03:23 UTC, as in wrangler.jsonc. */
const AT_MS = (3 * 60 + 23) * 60_000;

/** When to clean up next, if it is `now` and it was done at `last`. A machine that is off at that hour
 * every night does it as soon as it is on again. */
export function nextCleanup(now: number, last: number): number {
  const today = Math.floor(now / DAY_MS) * DAY_MS + AT_MS;
  const before = today <= now ? today : today - DAY_MS;
  return last < before ? now : before + DAY_MS;
}
