/** "1 input", "3 inputs", "2 entries". */
export const plural = (n: number, one: string, many = one + 's'): string => `${n} ${n === 1 ? one : many}`;

export const message = (error: unknown): string =>
  error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error);
