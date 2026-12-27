// Windows packaging regression. Measure process exit and the end of both captured pipes.
import path from 'node:path';
import fs from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { parseArgs } from 'node:util';
import { setTimeout as sleep } from 'node:timers/promises';
const { values: arg } = parseArgs({ options: { exe: { type: 'string' }, out: { type: 'string' } } });
if (!arg.exe || !arg.out) throw Error('Use --exe PATH --out FRESH_DIR');
const exe = fs.realpathSync(arg.exe),
  out = path.resolve(arg.out);
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.mkdirSync(out, { mode: 0o700 });
const doc = { started: new Date().toISOString(), rows: [] };
const file = path.join(out, 'launch.json');
const save = () => fs.writeFileSync(file, JSON.stringify(doc, null, 2));
const standard = Object.fromEntries(
  Object.entries(process.env).filter(([k]) =>
    /^(systemroot|windir|comspec|path|pathext|systemdrive|os|programdata|programfiles|processor_architecture)$/i.test(
      k,
    ),
  ),
);
for (const name of ['sidecar', 'launcher']) {
  const bin = name === 'sidecar' ? path.join(path.dirname(exe), 'mukade-chat.exe') : exe;
  const dir = path.join(out, name);
  fs.mkdirSync(dir);
  const env = {
    ...standard,
    MUKADE_DATA_DIR: path.join(dir, 'data'),
    USERPROFILE: dir,
    HOME: dir,
    APPDATA: dir,
    LOCALAPPDATA: dir,
    TEMP: dir,
    TMP: dir,
  };
  const opts = { env, cwd: dir, windowsHide: true, timeout: 15000 };
  const cmd = (what) => spawnSync(bin, ['chat', what], { ...opts, encoding: 'utf8' });
  for (let round = 1; round <= 3; round++) {
    const row = { name, round },
      start = performance.now();
    const ms = () => Math.round(performance.now() - start);
    const child = spawn(bin, ['chat', 'start'], opts);
    child.stdin.end();
    child.stdout.resume();
    child.stderr.resume();
    child.once('exit', (code) => {
      row.exitMs = ms();
      row.exit = code;
    });
    child.once('close', () => (row.closeMs = ms()));
    while (row.exitMs === undefined && ms() < 15000) await sleep(20);
    const status = cmd('status');
    row.running = status.status === 0 && status.stdout.includes('"running"');
    while (row.closeMs === undefined && ms() < (row.exitMs || 0) + 1800) await sleep(25);
    row.closedBeforeStop = row.closeMs !== undefined;
    row.stopMs = ms();
    const stop = cmd('stop');
    row.stopped = stop.status === 0;
    for (let n = 0; n < 100 && row.closeMs === undefined; n++) await sleep(20);
    row.ok = row.exit === 0 && row.running && row.closedBeforeStop && row.stopped;
    doc.rows.push(row);
    save();
    console.log(JSON.stringify(row));
    if (!row.stopped) break;
  }
}
doc.ended = new Date().toISOString();
save();
if (doc.rows.some((r) => !r.ok)) process.exitCode = 1;
