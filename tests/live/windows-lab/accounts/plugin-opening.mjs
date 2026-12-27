// Use the same --serve process and requests as Projects. Timings exclude fixture creation and assertions.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fixture, digest, python, pack } from './project-fixture.mjs';
import { createInterface } from 'node:readline';
import { once } from 'node:events';
import { env, lab, root, write } from './profiles.mjs';
import { id, bin, target, report, verdict, assert, finish, inventory } from './plugin-lab.mjs';

const exe = path.resolve(process.env.MUKADE_MP_CLI || path.join(lab, 'Mukade/mukade-plugin-cli.exe'));
const results = path.join(root, 'opening.json');
const evidence = { id, started: report.started, runtime: process.version, steps: [] };
let child,
  lines,
  seq = 0,
  stage = 'open.prepare';
const save = () => write(results, evidence);
// The detail and the native installer run concurrently. Route by id because
// a slow installer may finish after a subsequent read.
const waiting = new Map();
async function receive() {
  let failure = new Error('Plugin service stopped');
  try {
    for await (const line of lines) {
      const reply = JSON.parse(line);
      const key = reply.schema ? 0 : reply.id;
      const pending = waiting.get(key);
      assert(pending, 'Unknown reply');
      pending.resolve(reply);
    }
  } catch (e) {
    failure = e;
  } finally {
    for (const pending of waiting.values()) pending.reject(failure);
  }
}
function waitFor(key, label, timeout) {
  let timer;
  const promise = new Promise((resolve, reject) => {
    waiting.set(key, { resolve, reject, label, started: new Date().toISOString() });
    timer = setTimeout(() => reject(Error(label + ' timed out after ' + timeout + ' ms')), timeout);
  });
  return promise.finally(() => {
    clearTimeout(timer);
    waiting.delete(key);
  });
}
function saveProgress() {
  evidence.pending = [...waiting.values()].map(({ label, started }) => ({ label, started }));
  save();
}
async function request(action, payload = {}, label = action) {
  const key = ++seq;
  const command = { action: label, exit: null };
  report.commands.push(command);
  const timed = waitFor(key, label, ['open_project', 'sync_project'].includes(action) ? 1200000 : 180000);
  saveProgress();
  const start = performance.now();
  try {
    child.stdin.write(JSON.stringify({ id: key, op: 'plugins', args: { action, payload } }) + '\n');
    const reply = await timed;
    command.ms = Math.round(performance.now() - start);
    assert(reply.ok, reply.error?.message || 'Protocol failure');
    command.exit = 0;
    return reply.result;
  } finally {
    command.ms ??= Math.round(performance.now() - start);
    evidence.steps.push({ ...command });
    saveProgress();
    console.log(id, label, command.ms, command.exit === 0 ? 'ok' : 'failed');
  }
}
async function run() {
  if (![bin, exe, pack, python].every((f) => f && fs.existsSync(f))) {
    verdict(stage, 'BLOCKED', 'Need client, plugin service, sources and embedded Python');
    return;
  }
  report.serviceSha256 = evidence.serviceSha256 = digest(exe);
  report.baselineSha256 = evidence.baselineSha256 = digest(
    path.join(path.dirname(exe), 'resources/factory/mukade/baseline.py'),
  );
  const simple = fixture('base'),
    pair = fixture('collection');
  child = spawn(exe, ['--serve'], { env, cwd: root, windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] });
  lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  await once(child, 'spawn');
  const hello = waitFor(0, 'start', 15000);
  void receive();
  assert((await hello).schema === 'mukade.serve/1', 'Wrong protocol');
  const registry = () => request('registry');
  await request('save_target', { revision: (await registry()).revision, target });
  assert(!inventory(await request('scan')).length, 'Expected empty inventory');
  verdict(stage, 'PASS');
  for (const [kind, { file, newer }] of [
    ['single', simple],
    ['collection', pair],
  ]) {
    for (const phase of ['new', 'repeat', 'update']) {
      stage = 'open.' + kind + '.' + phase;
      if (phase === 'update') fs.copyFileSync(newer, file);
      const version = phase === 'update' ? '0.2.0' : '0.1.0';
      const expected = digest(file);
      const row = await request('open_project', { path: file, defer_native: true }, stage);
      const ms = report.commands.at(-1).ms;
      assert(
        row.id === 'tester' && row.digest === expected && row.plugin.version === version,
        'Wrong identity, digest or version',
      );
      const pending = row.native_pending;
      assert(
        !pending || (kind === 'collection' && !row.native && pending.revision.digest === expected),
        'Unsafe deferred state',
      );
      if (kind === 'collection') evidence.mode = pending ? 'deferred' : 'blocking';
      const [sync, detail] = await Promise.allSettled([
        pending ? request('sync_project', pending, stage + '.sync') : Promise.resolve(row.native),
        request('project', { id: row.id }, stage + '.detail'),
      ]);
      if (sync.status === 'rejected') throw sync.reason;
      if (detail.status === 'rejected') throw detail.reason;
      const native = sync.value,
        info = detail.value;
      assert(info.digest === expected && info.plugin.version === version, 'Detail did not refresh');
      const detailMs = report.commands.find((c) => c.action === stage + '.detail').ms;
      const syncMs = report.commands.find((c) => c.action === stage + '.sync')?.ms;
      if (kind === 'collection') {
        assert(native && !native.error, native?.error || 'Native result missing');
        assert(
          native.applied === (phase === 'repeat' ? 0 : 3),
          'Unexpected applied count ' + native.applied + ' ' + JSON.stringify(native.warnings),
        );
      } else assert(!native, 'Unexpected native install');
      if (kind === 'collection') {
        const items = inventory(await request('scan', {}, stage + '.inventory'));
        assert(
          items.length === 3 && items.every((x) => x.managed && x.version === version),
          'Expected three managed plugins at ' + version,
        );
      }
      verdict(
        stage,
        'PASS',
        ms +
          ' ms open + ' +
          detailMs +
          ' ms detail, ' +
          (pending ? syncMs + ' ms background, ' : '') +
          (native?.applied ?? 0) +
          ' applied, version ' +
          version,
      );
    }
    if (kind === 'single') await request('remove_project', { id: 'tester', revision: (await registry()).revision });
  }
}
try {
  await run();
} catch (e) {
  verdict(stage, 'FAIL', e.message);
} finally {
  if (child?.pid && child.exitCode === null) {
    child.stdin.end();
    const timer = setTimeout(() => child.kill(), 5000);
    try {
      const [code] = await once(child, 'exit');
      if (code !== 0) verdict('open.exit', 'FAIL', 'Sidecar exit ' + code);
    } finally {
      clearTimeout(timer);
    }
  }
  finish();
  evidence.ended = report.ended;
  evidence.passed = report.steps.length === 7 && report.steps.every((s) => s.state === 'PASS');
  save();
}
