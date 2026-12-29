// How the control panel says times, days, places, systems and counts. The panel is in English, so
// its dates and places are too, whatever the browser's language; times are in the owner's time zone
// and a code's last day is in UTC, as the apps count it.

import { dayOfExpiry } from './codes.js';

const LOCALE = 'en-GB';
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
export const DAY = 24 * HOUR;

/** The systems a device can say it has, in the order the filters list them. */
export const SYSTEMS = { macos: 'macOS', windows: 'Windows', linux: 'Linux', android: 'Android', web: 'Jellyfesh Web' };

export function systemName(platform) {
  return SYSTEMS[platform] ?? platform ?? 'Unknown System';
}

/** "1 code", "3 codes". */
export function count(n, one, many = `${one}s`) {
  return `${number(n)} ${n === 1 ? one : many}`;
}

export function number(n) {
  return new Intl.NumberFormat(LOCALE).format(n);
}

/** A day written YYYY-MM-DD: "14 Dec 2026". */
export function formatDay(day) {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(LOCALE, { dateStyle: 'medium', timeZone: 'UTC' });
}

/** The same day without its year, for the charts: "14 Dec". */
export function shortDay(day) {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(LOCALE, { day: 'numeric', month: 'short', timeZone: 'UTC' });
}

/** The last day an expiry's code works, as the owner picked it (UTC). */
export function formatExpiry(ms) {
  return formatDay(dayOfExpiry(ms));
}

/** "14 Dec 2026, 17:03", or "—". */
export function formatTime(ms) {
  return ms == null ? '—' : new Date(ms).toLocaleString(LOCALE, { dateStyle: 'medium', timeStyle: 'short' });
}

/** The whole time, for hovering: "Monday 14 December 2026 at 17:03:21". */
export function exactTime(ms) {
  return new Date(ms).toLocaleString(LOCALE, { dateStyle: 'full', timeStyle: 'medium' });
}

const RELATIVE = new Intl.RelativeTimeFormat(LOCALE, { numeric: 'always' });

/** How long ago `ms` was at `now`: "just now", "3 minutes ago", "2 days ago"; after 30 days, the day. */
export function ago(ms, now) {
  const past = Math.max(0, now - ms);
  if (past < MINUTE) return 'just now';
  if (past < HOUR) return RELATIVE.format(-Math.floor(past / MINUTE), 'minute');
  if (past < DAY) return RELATIVE.format(-Math.floor(past / HOUR), 'hour');
  if (past < 30 * DAY) return RELATIVE.format(-Math.floor(past / DAY), 'day');
  return new Date(ms).toLocaleDateString(LOCALE, { dateStyle: 'medium' });
}

/** A country by its code, as Cloudflare says it. */
export function countryName(code) {
  if (code === 'T1') return 'The Tor Network';
  if (!code || code === 'XX') return 'Unknown';
  try {
    return new Intl.DisplayNames(LOCALE, { type: 'region' }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** "Wellington, New Zealand", or "" once the place is gone (after 30 days). */
export function placeName({ country, city }) {
  return [city, country ? countryName(country) : null].filter(Boolean).join(', ');
}

/** A device id in short: "0123…cdef". */
export function shortId(id) {
  return id ? `${id.slice(0, 4)}…${id.slice(-4)}` : '—';
}

/** What a device is called: its model, or its system when it says none. */
export function deviceName({ model, platform }) {
  return model || systemName(platform);
}
