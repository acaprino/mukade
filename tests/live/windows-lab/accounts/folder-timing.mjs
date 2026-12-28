// Node 24, two local copies of apps/desktop/src/tree.ts. No WebView or model calls.
import { deepStrictEqual } from 'node:assert';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const files = process.argv.slice(2);
if (files.length !== 2) throw Error('node folder-timing.mjs before.ts after.ts');
const sources = await Promise.all(files.map(async file => {
  const { folders } = await import(pathToFileURL(resolve(file)).href);
  const sha256 = createHash('sha256').update(readFileSync(file)).digest('hex');
  return { folders, sha256 };
}));
const tests = [];
for (const n of [10, 1000, 2000]) {
  const rows = Array.from({ length: Math.max(n, 1000) }, (_, i) => ({
    id: String(i), cwd: 'C:\\MukadeLab\\runs\\performance\\work\\project-' + String(i % n).padStart(4, '0'),
  }));
  const cases = sources.map(({ folders }) => {
    folders(rows.slice(0, 12));
    let output;
    const ms = Array.from({ length: 3 }, () => {
      const start = performance.now();
      output = folders(rows);
      return Number((performance.now() - start).toFixed(3));
    });
    return { ms, output };
  });
  deepStrictEqual(cases[0].output, cases[1].output);
  tests.push({ sessions: rows.length, folders: n, before_ms: cases[0].ms, after_ms: cases[1].ms, equal: true });
}
console.log(JSON.stringify({ node: process.version, sha256: sources.map(s => s.sha256), tests }));
