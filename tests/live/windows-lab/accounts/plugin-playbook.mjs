// Run each suite in a new isolated Windows profile. --collect only reads existing results.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';

const cli = ['pi', 'opencode', 'claude_code', 'codex', 'antigravity', 'deepseek_harness', 'hermes'];
const { values: options } = parseArgs({
  options: {
    lab: { type: 'string' },
    'mukade-dir': { type: 'string' },
    run: { type: 'string' },
    only: { type: 'string' },
    collect: { type: 'boolean' },
    suite: { type: 'string' },
    'mp-cli': { type: 'string' },
  },
});
const { run, collect } = options;
if (!options.lab || !run || !/^[a-zA-Z0-9_-]+$/.test(run)) throw Error('Use --lab DIR --run UNIQUE');
const lab = fs.realpathSync(options.lab);
const appDir = path.resolve(options['mukade-dir'] || path.join(lab, 'Mukade'));
if (!collect && (process.platform !== 'win32' || !fs.existsSync(path.join(appDir, 'mukade.exe'))))
  throw Error('Use setup.ps1 on Windows first');
const cases = {
  store: 'store.verify',
  opening:
    'open.prepare open.single.new open.single.repeat open.single.update open.collection.new open.collection.repeat open.collection.update',
  window: 'window.open window.check.install window.install window.check.update window.update window.close',
  recovery: 'pair.create pair.install pair.scoped journal.interrupted journal.resume pair.disabled pair.restore',
  cycle:
    'target.save target.overlap target.revision inventory.empty target.disabled source.inspect source.save target.in-use source.resolve plan.invalid install.preview install.apply install.repeat install.replay cleanup.keep update.review update.apply update.repeat repair.forced repair.unavailable maintenance.recover cleanup.preview cleanup.apply registry.forget isolation.sentinels isolation.profile',
  maintenance:
    'target.native inventory.empty target.rename target.disabled mcp.status store.selection invalid.source jsonc.protect git.subdirectory pin.freeze pin.follow pin.rollback pin.return scoped.reinstall native.toggle custom.instructions repair.edited registry.adopt watch.consent watch.create watch.append watch.restore sync.automatic bulk.pair cleanup.skip cleanup.immediate cleanup.reset',
  edge: 'import.review discover.profile registry.read jobs.refuse settings.refuse target.unsupported target.save inventory.empty source.incompatible source.save plan.stale settings.background export.nonproject sync.manual routes.preview routes.hooks cleanup.protect',
  session:
    'session.pair session.mcp session.hook session.command session.update session.disable session.enable session.remove',
  project:
    'archive.pack archive.resolve archive.unsupported archive.stale archive.export archive.install archive.damaged archive.recover',
};
const scope = {
  store: [],
  recovery: cli.filter((n) => n !== 'hermes'),
  session: ['pi', 'opencode', 'claude_code', 'codex'],
  project: ['opencode', 'claude_code', 'codex'],
  'session.disable': ['claude_code', 'codex'],
  'session.enable': ['claude_code', 'codex'],
  'session.mcp': ['claude_code', 'codex'],
  'session.hook': ['claude_code'],
  'session.command': ['claude_code'],
  'watch.restore': ['pi', 'opencode'],
  'jsonc.protect': ['opencode'],
};
const chosen = options.only?.split(',') ?? cli;
const suites = options.suite?.split(',') ?? Object.keys(cases);
if (
  !chosen.every((n) => cli.includes(n)) ||
  !suites.every((n) => Object.hasOwn(cases, n)) ||
  new Set(chosen).size !== chosen.length ||
  new Set(suites).size !== suites.length
)
  throw Error('Invalid harness or suite');
const runs = path.join(lab, 'runs');
const out = path.join(runs, 'pl-' + run);
const plan = chosen.flatMap((id) =>
  suites
    .filter((s) => !scope[s] || scope[s].includes(id))
    .map((suite) => ({
      id,
      suite,
      folder: 'pl-' + run + '-' + suite + '-' + id,
      expected: cases[suite].split(' ').filter((k) => !scope[k] || scope[k].includes(id)),
    })),
);
if (suites.includes('store'))
  plan.unshift({ id: 'mp', suite: 'store', folder: 'mp-' + run + '-store', expected: ['store.verify'] });
const override = options['mp-cli'];
if (override && suites.some((s) => !['opening', 'store'].includes(s)))
  throw Error('Use --mp-cli with --suite opening,store or one of them');
const service = path.resolve(override || path.join(appDir, 'mukade-plugin-cli.exe'));
if (!collect && suites.some((s) => ['opening', 'store'].includes(s))) {
  if (
    !fs.statSync(service).isFile() ||
    !fs.existsSync(path.join(path.dirname(service), 'resources/factory/mukade/baseline.py'))
  )
    throw Error('Need the plugin CLI with its own resources');
}
if (!plan.length) throw Error('No applicable tests');
if (!collect && [out, ...plan.map((t) => path.join(runs, t.folder))].some((f) => fs.existsSync(f)))
  throw Error('Choose a new --run tag');
const manifest = path.join(out, 'plan.json');
const folders = plan.map((p) => p.folder);
if (collect) {
  if (
    fs.existsSync(manifest) &&
    JSON.stringify(JSON.parse(fs.readFileSync(manifest, 'utf8'))) !== JSON.stringify(folders)
  )
    throw Error('Use the same suites and clients as the original run');
  if (!folders.some((folder) => fs.existsSync(path.join(runs, folder)))) throw Error('No profiles to collect');
} else {
  fs.mkdirSync(runs, { recursive: true });
  fs.mkdirSync(out);
  fs.writeFileSync(manifest, JSON.stringify(folders), { flag: 'wx' });
}
fs.mkdirSync(out, { recursive: true });
const rows = [],
  timings = [],
  evidence = [];
const csv = (v) =>
  '"' +
  String(v ?? '')
    .replace(/[\r\n]+/g, ' ')
    .replace(/"/g, '""')
    .replace(/^[=+@-]/, "'$&") +
  '"';
const serialize = (arr, keys) =>
  [keys.join(','), ...arr.map((x) => keys.map((k) => csv(x[k])).join(','))].join('\r\n') + '\r\n';
function flush() {
  const totals = {};
  for (const r of rows) totals[r.state] = (totals[r.state] ?? 0) + 1;
  const summary = { run, totals, suitesPlanned: plan.length, suitesRead: evidence.length, evidence, rows, timings };
  fs.writeFileSync(path.join(out, 'plugins.json'), JSON.stringify(summary, null, 2));
  fs.writeFileSync(path.join(out, 'plugins.csv'), serialize(rows, ['id', 'suite', 'test', 'state', 'detail']));
  fs.writeFileSync(
    path.join(out, 'commands.csv'),
    serialize(timings, ['id', 'suite', 'number', 'action', 'ms', 'exit']),
  );
  return totals;
}
for (const { id, suite, folder, expected } of plan) {
  let launch;
  if (!collect) {
    const script = fileURLToPath(
      new URL(suite === 'store' ? './mp-store.mjs' : './plugin-' + suite + '.mjs', import.meta.url),
    );
    const args = [script, '--lab', lab, '--run', folder];
    if (options['mukade-dir']) args.push('--mukade-dir', appDir);
    if (suite !== 'store') args.push('--only', id);
    launch = spawnSync(process.execPath, args, {
      env: { ...process.env, MUKADE_MP_CLI: service },
      stdio: 'inherit',
      windowsHide: true,
    });
  }
  let record;
  try {
    let raw = JSON.parse(
      fs.readFileSync(path.join(runs, folder, suite === 'store' ? 'mp.json' : 'plugin-results.json'), 'utf8'),
    );
    if (suite === 'store') {
      const passed =
        raw.passed === true &&
        raw.count === 6 &&
        raw.samples.length === 18 &&
        raw.samples.every((x) => typeof x.label === 'string' && Number.isFinite(x.ms) && x.ms >= 0);
      raw = {
        id,
        started: raw.start,
        ended: raw.ended,
        steps: [
          { test: 'store.verify', state: passed ? 'PASS' : 'FAIL', detail: raw.samples.length + ' / 18 samples' },
        ],
        commands: raw.samples.map(({ label, ms }) => ({ action: label, ms, exit: 0 })),
        serviceSha256: raw.serviceSha256,
        baselineSha256: raw.baselineSha256,
      };
    }
    if (raw.id === id && Array.isArray(raw.steps) && Array.isArray(raw.commands)) record = raw;
  } catch {}
  const states = record?.steps ?? [];
  const add = (x) => rows.push({ id, suite, ...x });
  for (const test of expected) {
    const matches = states.filter((row) => row.test === test);
    add(
      matches.length === 1
        ? matches[0]
        : {
            test,
            state: 'BLOCKED',
            detail: matches.length ? 'Repeated result' : 'No result. Check earlier steps or runner exit.',
          },
    );
  }
  for (const item of states) if (!expected.includes(item.test)) add(item);
  if (
    !record?.ended ||
    (launch && launch.status !== 0 && !states.some((x) => ['BLOCKED', 'FAIL'].includes(x.state)))
  ) {
    add({ test: 'runner.exit', state: 'FAIL', detail: launch?.error?.code || 'Incomplete run or unexpected exit' });
  }
  evidence.push({
    id,
    suite,
    folder,
    started: record?.started,
    ended: record?.ended,
    exit: launch?.status,
    serviceSha256: record?.serviceSha256,
    baselineSha256: record?.baselineSha256,
  });
  record?.commands.forEach((v, n) => timings.push({ id, suite, number: n + 1, ...v }));
  flush();
}
const totals = flush();
console.log(out, JSON.stringify(totals));
if (totals.FAIL || totals.BLOCKED) process.exitCode = 1;
