// Cost of the seven read-only Hermes preflights. Do not retain their contents.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { env, options, root, work, write } from './profiles.mjs';

const bin = env.MUKADE_HERMES_EXE,
  file = path.join(root, 'preflight.json');
if (!bin || fs.existsSync(file) || !options.run.startsWith('conn-') || fs.readdirSync(env.HERMES_HOME).length)
  throw Error('Use an empty conn- profile on a lab with Hermes installed');
const report = { started: new Date().toISOString(), rows: [] };
const names = ['custom_providers', 'providers', 'auxiliary', 'model', 'fallback_providers', 'fallback_model'];
for (const name of ['plugins', ...names]) {
  const args = name === 'plugins' ? ['plugins', 'list', '--json'] : ['config', 'get', name, '--json'];
  const start = performance.now();
  const r = spawnSync(bin, args, {
    cwd: work,
    env,
    encoding: 'utf8',
    timeout: 60000,
    windowsHide: true,
    maxBuffer: 16000000,
  });
  const ms = Math.round(performance.now() - start);
  let json = false;
  try {
    JSON.parse(r.stdout);
    json = true;
  } catch {}
  const absent =
    name !== 'plugins' && r.status !== 0 && String(r.stderr + r.stdout).includes('Config key not set: ' + name);
  const row = { name, ms, exit: r.status, absent, ok: absent || (r.status === 0 && json) };
  report.rows.push(row);
  write(file, report);
  console.log(JSON.stringify(row));
}
report.ms = report.rows.reduce((s, r) => s + r.ms, 0);
report.ended = new Date().toISOString();
write(file, report);
if (report.rows.some((r) => !r.ok)) process.exitCode = 1;
