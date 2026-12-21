// The times the window writes, in the locale of the app's language (Sigrid's `LOCALE_BY_LANGUAGE` for the `lang` main.tsx gives
// Imago), never the system's, and on a 24-hour clock everywhere: a short form for lists, the clock of an event, and one long form
// for details. Pure, so `tests/time.test.ts` runs them without a window.
import { LOCALE_BY_LANGUAGE } from '@acaprino/sigrid';

/** The language of the window's words: Imago's `lang`. */
export const LANG = 'en';
const LOCALE = LOCALE_BY_LANGUAGE[LANG];

const HOURS = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
const CLOCK = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' });
const DAY = new Intl.DateTimeFormat(LOCALE, { month: 'short', day: 'numeric' });
const DATE = new Intl.DateTimeFormat(LOCALE, { month: 'short', day: 'numeric', year: 'numeric' });
const LONG = new Intl.DateTimeFormat(LOCALE, { dateStyle: 'medium', timeStyle: 'medium', hourCycle: 'h23' });

/** A time that does not read as a date: itself, as it was written. */
function parsed(iso: string): Date | null {
  const time = new Date(iso);
  return Number.isNaN(time.getTime()) ? null : time;
}

/** A short time: hh:mm today, «yesterday», else the day, with its year when it is not this one. */
export function shortTime(iso: string | null | undefined, now = new Date()): string {
  if (!iso) return '';
  const time = parsed(iso);
  if (!time) return iso.slice(0, 16);
  if (time.toDateString() === now.toDateString()) return HOURS.format(time);
  const yesterday = new Date(now); yesterday.setDate(now.getDate() - 1);
  if (time.toDateString() === yesterday.toDateString()) return 'yesterday';
  return (time.getFullYear() === now.getFullYear() ? DAY : DATE).format(time);
}

/** The clock of an event: hh:mm:ss. */
export function clockTime(iso: string): string {
  const time = parsed(iso);
  return time ? CLOCK.format(time) : iso;
}

/** The whole date and time, for details. */
export function longTime(iso: string | Date): string {
  const time = typeof iso === 'string' ? parsed(iso) : iso;
  return time ? LONG.format(time) : String(iso);
}
