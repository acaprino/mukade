/** "1 input", "3 inputs", "2 entries". */
export const plural = (n: number, one: string, many = one + 's'): string => `${n} ${n === 1 ? one : many}`;

/** A Windows folder without the `\\?\` that the service keeps before a resolved one. */
export const plainPath = (path: string): string => path.replace(/^\\\\\?\\(UNC\\)?/i, (_, unc?: string) => (unc ? '\\\\' : ''));
const flat = (path: string): string => plainPath(path).replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
/** The same folder, whatever the slashes, the case or a slash at the end. */
export const samePath = (a: string, b: string): boolean => flat(a) === flat(b);

export const message = (error: unknown): string =>
  error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error);
