// The manual is bundled with the desktop app. A link can only select a bundled page or show a
// copyable web address. Even a pasted command is always just text, never a request to the shell.
export const home = 'usage/README.md';
export type Topic = { path: string; heading: string; anchor: string; body: string; command?: string };
export const fold = (s: string) => s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().trim();

export function search(topics: Topic[], input: string): Topic[] {
  const phrase = fold(input).replace(/\s+/g, ' ');
  if (!phrase) return [];
  const words = phrase.split(' ');
  return topics.flatMap(topic => {
    const title = fold(topic.command ?? topic.heading);
    const source = title + ' ' + topic.body;
    if (!words.every(w => source.includes(w))) return [];
    const score = title === phrase ? 5 : title.includes(phrase) ? 4 : words.every(w => title.includes(w)) ? 3
      : topic.body.includes(phrase) ? 2 : 1;
    return [{ topic, score }];
  }).sort((a, b) => b.score - a.score).map(hit => hit.topic);
}

export function linkTarget(from: string, href: string, pages: Set<string>) {
  const base = 'https://github.com/acaprino/mukade/blob/develop/docs/';
  try {
    const url = new URL(href, base + from);
    if (!['https:', 'http:'].includes(url.protocol)) return null;
    if (url.href.startsWith(base)) {
      const file = decodeURIComponent(url.href.slice(base.length).split(/[?#]/)[0]);
      const path = file.endsWith('/') ? file + 'README.md' : file;
      if (pages.has(path)) return { local: path + (url.hash ? '#' + decodeURIComponent(url.hash.slice(1)) : '') };
    }
    return { web: url.href };
  } catch {
    return null;
  }
}

export const inputs: Record<string, { label: string; hint: string; defaultValue?: string }> = {
  SESSION_ID: { label: 'Session ID', hint: 'Full ID from mukade list' },
  FOLDER: { label: 'Folder', hint: 'Full path' },
  ROOM_NAME: { label: 'Room name', hint: 'e.g. review', defaultValue: 'review' },
  ROOM_ID: { label: 'Room ID', hint: 'room_id from mukade chat rooms' },
  SINCE: { label: 'Start time (UTC)', hint: '2026-01-01T00:00:00Z', defaultValue: '2026-01-01T00:00:00Z' },
  PROMPT: { label: 'Prompt', hint: 'Leave out private data', defaultValue: 'Reply with the word ready.' },
  PROFILE: { label: 'API profile', hint: 'Name from mukade endpoints', defaultValue: 'local' },
  TARGET: { label: 'Installed copy', hint: 'target from vago list --json' },
};
const placeholder = /\{([A-Z_]+)\}/g;
export const fieldsOf = (source: string) => [...new Set(Array.from(source.matchAll(placeholder), m => m[1]))].filter(k => Object.hasOwn(inputs, k));

export function inputError(name: string, value: string): string | undefined {
  if (!value.trim()) return 'Enter a value to enable copying.';
  // PowerShell also treats typographic quotes as delimiters. Keep each substitution one argument.
  if (/[\p{Cc}‘’“”‚„‛‟\u2028\u2029]/u.test(value) || value.trimStart().startsWith('-')) return 'Remove control characters, smart quotes and leading hyphens.';
  if (name === 'ROOM_NAME' && !/^[a-z0-9][a-z0-9_-]{0,63}$/.test(value)) return 'Start with a lowercase letter or digit. Use up to 64 lowercase letters, digits, hyphens or underscores.';
  if (name === 'SINCE' && (!/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(value) || !Number.isFinite(Date.parse(value))
    || new Date(value).toISOString().replace('.000Z', 'Z') !== value)) return 'Use a valid UTC time such as 2026-01-01T00:00:00Z.';
}

export function commandText(source: string, fields: Record<string, string>, shell: 'bash' | 'powershell'): string {
  return source.replace(placeholder, (token, key: string) => {
    if (!Object.hasOwn(inputs, key) || inputError(key, fields[key] ?? '')) return token;
    const value = fields[key].replaceAll("'", shell === 'bash' ? "'\\''" : "''");
    return "'" + value + "'";
  });
}
