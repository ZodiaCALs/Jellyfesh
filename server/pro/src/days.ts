// Days, as the server counts them: in UTC.

export const DAY_MS = 86_400_000;

/** The day in UTC, YYYY-MM-DD: the days uses are counted by. */
export function utcDay(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10);
}
