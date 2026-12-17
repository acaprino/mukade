/** "1 input", "3 inputs", "2 entries". */
export const plural = (n: number, one: string, many = one + 's'): string => `${n} ${n === 1 ? one : many}`;

/** A Windows folder without the `\\?\` that the service keeps before a resolved one. */
export const plainPath = (path: string): string => path.replace(/^\\\\\?\\(UNC\\)?/i, (_, unc?: string) => (unc ? '\\\\' : ''));
const flat = (path: string): string => plainPath(path).replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
/** The same folder, whatever the slashes, the case or a slash at the end. */
export const samePath = (a: string, b: string): boolean => flat(a) === flat(b);

export const message = (error: unknown): string =>
  error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error);

/** An amount in dollars: cents, or four places for less than a cent. */
export const money = (n: number): string => '$' + (n > 0 && n < 0.01 ? n.toFixed(4) : n.toFixed(2));
/** How long a run took: "4.2 s", "2 min 5 s". */
export function took(ms: number): string {
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(1)} s`;
  const t = Math.round(s);
  return `${Math.floor(t / 60)} min ${t % 60} s`;
}
/** An ISO time as a date and an hour ("18 Nov 2026, 12:00"); anything that is no time, as it came. */
export function at(iso: string): string {
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? iso : new Date(ms).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' });
}
/** The date part of an ISO time ("2026-11-10"). */
export const day = (iso: string): string => /^\d{4}-\d{2}-\d{2}/.exec(iso)?.[0] ?? iso;
/** A message for a notice: its first line, at most 300 characters. The whole one is where it is kept (the run's card, Activity). */
export function brief(text: string): string {
  const line = text.split('\n', 1)[0];
  return line.length > 300 ? `${line.slice(0, 299)}…` : line === text ? text : `${line}…`;
}
/** A request only the shell answers (a file dialog, a folder), refused by a shell that does not know it yet: the service says "Unknown ... action: <name>". */
export const unknownTo = (e: unknown, action: string): boolean => /unknown/i.test(message(e)) && message(e).includes(action);
