// Alternate the two CLIs over exactly the same synthetic collection. No model or install.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { env, work, options, root, write } from './profiles.mjs';

const n = Number(options.folders);
if (![10, 250, 500, 1000, 2000].includes(n)) throw Error('Reuse the run and --folders value from desktop.mjs');
const dir = join(root, 'load-' + n);
const count = Number(readFileSync(join(dir, 'complete.txt'), 'utf8'));
const executables = [options.before, options.after].map(file => resolve(file));
const report = {
  folders: n, count, sha256: executables.map(file => createHash('sha256').update(readFileSync(file)).digest('hex')),
  samples: [],
};
let ref;
for (const index of [0, 1, 1, 0, 0, 1]) {
  const started = performance.now();
  const result = spawnSync(executables[index], ['list', 'pi'], {
    cwd: work, env: { ...env, PI_CODING_AGENT_DIR: dir }, encoding: 'utf8',
    windowsHide: true, timeout: 90000, maxBuffer: 16000000,
  });
  const ms = Math.round(performance.now() - started);
  assert.equal(result.status, 0);
  const rows = result.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line));
  assert.equal(rows.length, count);
  ref ??= rows;
  assert.deepEqual(rows, ref);
  report.samples.push({ build: index ? 'after' : 'before', ms });
  console.log(n, report.samples.at(-1).build, ms);
}
write(join(root, 'list-pi-' + n + '.json'), { ...report, equal: true });
