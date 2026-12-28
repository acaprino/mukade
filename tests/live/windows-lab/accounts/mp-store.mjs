// Exercise the same persistent sidecar and protocol that the Windows desktop uses.
// node mp-store.mjs --lab C:\MukadeLab --run mp-baseline
import fs from 'node:fs';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
import { appDir, env, lab, root, write, mkdir, options } from './profiles.mjs';

assert(process.platform === 'win32' && options.run.startsWith('mp-'));
assert(!fs.readdirSync(env.MUKADE_DATA_DIR).length);
fs.writeFileSync(path.join(root, '.mp-benchmark'), 'QA', { flag: 'wx' });
Object.assign(env, {
  GIT_CONFIG_NOSYSTEM: '1',
  GIT_CONFIG_GLOBAL: 'NUL',
  GIT_AUTHOR_NAME: 'QA',
  GIT_AUTHOR_EMAIL: 'qa@localhost',
  GIT_COMMITTER_NAME: 'QA',
  GIT_COMMITTER_EMAIL: 'qa@localhost',
  PYTHONDONTWRITEBYTECODE: '1',
});
const exe = path.resolve(process.env.MUKADE_MP_CLI ?? path.join(appDir, 'mukade-plugin-cli.exe'));
const servicePython = path.join(path.dirname(exe), 'resources/python/python.exe');
const python = fs.existsSync(servicePython) ? servicePython : path.join(appDir, 'resources/python/python.exe');
const repo = path.join(root, 'store');
mkdir(repo);
const run = (bin, args) => {
  const p = spawnSync(bin, args, { cwd: repo, env, windowsHide: true, encoding: 'utf8', timeout: 45000 });
  assert.equal(p.status, 0, p.stderr?.slice(-500) || p.error?.message);
};
const git = (...args) => run('git', args);
const files = path.join(root, 'projects');
mkdir(files);
run(python, [
  path.join(lab, 'src/crates/plugin-factory/tests/common/make_project.py'),
  path.join(lab, 'src/factory'),
  files,
  'base',
]);
const fixture = path.join(root, 'create.py');
write(
  fixture,
  `from pathlib import Path
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1]) as template:
    for name in sys.argv[3:]:
        Path(name).mkdir(exist_ok=True)
        with ZipFile(Path(name)/(name+".mp"),"w") as out:
            for info in template.infolist():
                key=info.filename.replace("tester",name)
                data=template.read(info).replace(b"tester",name.encode()).replace(b"0.1.0",sys.argv[2].encode())
                out.writestr(key,data,compress_type=info.compress_type)
`,
);
const names = Array.from({ length: 6 }, (_, n) => 'demo-' + String.fromCharCode(97 + n));
function publish(version, entries) {
  run(python, [fixture, path.join(files, 'base.mp'), version, ...entries]);
  git('add', '.');
  git('-c', 'commit.gpgsign=false', 'commit', '-qm', version);
}
git('init', '-q');
publish('0.1.0', names);
const fingerprint = (f) => createHash('sha256').update(fs.readFileSync(f)).digest('hex');
const serviceSha256 = fingerprint(exe);
const baselineSha256 = fingerprint(path.join(path.dirname(exe), 'resources/factory/mukade/baseline.py'));
const child = spawn(exe, ['--serve'], { env, cwd: root, windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] });
const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
const line = async () => {
  let timer;
  try {
    const result = await Promise.race([
      lines.next(),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error('Plugin RPC timed out after 180 s')), 180000);
      }),
    ]);
    assert(!result.done, 'Plugin service stopped');
    return JSON.parse(result.value);
  } finally {
    clearTimeout(timer);
  }
};
let seq = 0;
const results = {
  serviceSha256,
  baselineSha256,
  runtime: process.version,
  count: names.length,
  samples: [],
  start: new Date().toISOString(),
};
async function request(action, payload = {}, label = null) {
  const start = performance.now();
  child.stdin.write(JSON.stringify({ id: ++seq, op: 'plugins', args: { action, payload } }) + '\n');
  const answer = await line();
  const ms = Math.round(performance.now() - start);
  assert.equal(answer.id, seq);
  assert(answer.ok, answer.error?.message);
  if (label) {
    results.samples.push({ label, ms });
    console.log(label, ms);
    write(path.join(root, 'mp.json'), results);
  }
  return answer.result;
}
const file = (n) => path.join(repo, n, n + '.mp');
async function check(label, changed = false) {
  const r = await request('check', {}, label);
  assert(!r.errors?.length, JSON.stringify(r.errors));
  const registry = await request('registry');
  assert.equal(registry.plugins.length, names.length);
  for (const p of registry.plugins)
    assert.equal(p.resolved_project.version, changed && p.id === names[0] ? '0.2.0' : '0.1.0');
}
async function projects(label, changed = false) {
  const shown = await request('projects', {}, label);
  assert.equal(shown.length, names.length);
  for (const r of shown) {
    assert(!r.error, r.error);
    assert.equal(r.plugin.version, changed && r.id === names[0] ? '0.2.0' : '0.1.0');
  }
}
try {
  assert.equal((await line()).schema, 'mukade.serve/1');
  for (const name of names) {
    const revision = (await request('registry')).revision;
    await request('save_plugin', {
      revision,
      plugin: {
        id: name,
        name,
        source: pathToFileURL(repo).href + '#' + name,
        policy: 'head',
        pinned_version: '',
        distributions: [],
        targets: [],
      },
    });
  }
  await check('git.first');
  for (let i = 0; i < 3; i++) await check('git.repeat');
  for (const n of names) await request('open_project', { path: file(n) });
  for (let i = 0; i < 3; i++) await projects('projects.repeat');
  const inspect = () =>
    request(
      'inspect_plugin_source',
      { plugin: { id: 'local', name: 'local', source: file(names[0]), policy: 'head' } },
      'local.repeat',
    );
  for (let i = 0; i < 3; i++) assert.equal((await inspect()).resolved.resolved_project.version, '0.1.0');
  publish('0.2.0', [names[0]]);
  await check('git.oneChanged', true);
  await projects('projects.oneChanged', true);
  await check('git.afterUpdate', true);
  const original = fs.readFileSync(file(names[0]));
  try {
    fs.writeFileSync(file(names[0]), 'invalid');
    const list = await request('projects', {}, 'projects.invalid');
    assert.equal(list.filter((x) => x.error).length, 1);
    assert.equal(list.find((x) => x.error).id, names[0]);
  } finally {
    fs.writeFileSync(file(names[0]), original);
  }
  await projects('projects.repaired', true);
  // Two pinned inputs in a single .mp follow the same upstream. A new
  // upstream commit must be discovered even though the archive is untouched.
  const pair = path.join(root, 'pair');
  mkdir(pair);
  run(python, [
    path.join(lab, 'src/crates/plugin-factory/tests/common/make_project.py'),
    path.join(lab, 'src/factory'),
    pair,
    'collection',
  ]);
  await request('open_project', { path: path.join(pair, 'collection.mp') });
  async function checkInputs(status) {
    const r = await request('project_updates', { id: 'tester' }, 'inputs.' + status);
    assert.deepEqual(
      r.inputs.map((x) => [x.id, x.status]),
      [
        ['demo', status],
        ['second', status],
      ],
    );
    return r.digest;
  }
  const digest = await checkInputs('current');
  assert.equal(await checkInputs('current'), digest);
  git(
    '-C',
    path.join(pair, 'work/upstream'),
    '-c',
    'commit.gpgsign=false',
    'commit',
    '--allow-empty',
    '-qm',
    'next',
  );
  assert.equal(await checkInputs('behind'), digest);
  assert.equal(results.samples.length, 18);
} finally {
  if (child.pid && child.exitCode === null) {
    child.stdin.end();
    const timer = setTimeout(() => child.kill(), 5000);
    try {
      await once(child, 'exit');
    } finally {
      clearTimeout(timer);
    }
  }
}
assert.equal(child.exitCode, 0, 'Unexpected plugin service exit');
results.passed = true;
results.ended = new Date().toISOString();
write(path.join(root, 'mp.json'), results);
console.log('PASS');
