// Take local before/after evidence for M-754 or M-755. This tool cannot apply a plan.
// Run in a disposable Windows QA account. Keep the report local, as it includes paths.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, lstatSync, readFileSync, readdirSync, realpathSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

function digest(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
function records(home) {
  const sums = {};
  function visit(name) {
    const file = join(home, name);
    if (!existsSync(file)) return;
    const stat = lstatSync(file);
    assert.ok(!stat.isSymbolicLink(), 'Collegamento nel profilo di prova, verifica manualmente');
    if (stat.isDirectory()) {
      for (const child of readdirSync(file).sort()) visit(join(name, child));
    } else if (stat.isFile() && !/-shm$|-wal$/.test(name)) {
      sums[name] = digest(file);
    }
  }
  for (const name of ['config.yaml', '.env', 'state.db', 'sessions', 'cron', 'profiles']) visit(name);
  return sums;
}
function collect() {
  const [mode, binary, report] = process.argv.slice(2);
  assert.ok(['prima', 'dopo', 'annullato'].includes(mode) && binary && report,
    'Uso — node in-loco.mjs prima|dopo|annullato <vago.exe> <verbale.json>');
  const file = resolve(report);
  const vago = realpathSync(binary);
  const run = (...args) => JSON.parse(execFileSync(vago, args, {
    cwd: resolve('.'), stdio: ['ignore', 'pipe', 'pipe'], timeout: 60000, maxBuffer: 8 * 1024 * 1024,
  }));
  const identity = run('--identity');
  assert.equal(identity.name, 'vago');
  const hash = digest(vago);
  const events = () => run('history', '--json').entries.filter(e => e.harness === 'hermes' && e.action === 'uninstall');
  const save = (path, data) => writeFileSync(path, JSON.stringify(data, null, 2) + '\n', { flag: 'wx', mode: 0o600 });
  if (mode === 'prima') {
    const result = run('uninstall', '--json', '--dry-run', '--', 'hermes');
    const p = result.plan;
    assert.ok(!result.applied && p.explicit && p.harness === 'hermes' && p.method === 'script' && !p.folder);
    assert.ok(p.executable && existsSync(p.executable));
    const steps = p.steps.filter(step => step.startsWith('Run '));
    const safe = steps.length === 1 && steps[0].endsWith('["uninstall", "--yes"]');
    const files = records(p.home);
    const complete = ['config.yaml', '.env', 'state.db'].every(name => files[name]);
    const status = !safe ? 'DIFETTO_PIANO' : !complete ? 'DATI_INSUFFICIENTI' : 'PRONTO_PER_PROVA_UI';
    save(file, { status, identity, hash, at: Date.now(), vago, executable: p.executable, home: p.home,
      launcherHash: digest(p.executable), steps, files, last: events()[0]?.at ?? 0 });
    console.log(status, identity.version, p.executable, steps, Object.keys(files).length, 'file registrati');
    if (!safe) console.error('Fermati prima di confermare. Il comando previsto non è uninstall --yes.');
    if (!complete) console.error('Servono config.yaml, .env e state.db sintetici nel profilo QA.');
    if (!safe || !complete) process.exitCode = 2;
    return;
  }
  const before = JSON.parse(readFileSync(file, 'utf8'));
  assert.ok(before.vago === vago && before.hash === hash, 'Distribuzione cambiata');
  const { home, executable } = before;
  const rows = events().filter(e => e.at > before.last && e.at >= before.at && e.home === home).reverse();
  const installed = run('list', 'hermes', '--json').installations.filter(r => r.home.path === home && r.kind === 'system');
  const now = records(home);
  const changed = Object.keys(before.files).filter(name => before.files[name] !== now[name]);
  const present = existsSync(executable);
  const outcome = mode === 'annullato'
    ? present && digest(executable) === before.launcherHash && !rows.length && installed.some(r => r.executable?.path === executable)
    : before.status === 'PRONTO_PER_PROVA_UI' && !present && installed.some(r => !r.executable && r.status === 'not_found') &&
      rows.filter(r => r.state !== 'step').map(r => r.state).join() === 'started,completed' &&
      rows.filter(r => r.state === 'step' && r.detail === 'Run ' + executable).length === 1;
  const status = outcome && changed.length === 0 && Object.keys(before.files).length ? 'RISCONTRO_OK' : 'DA_VERIFICARE';
  save(file + '.' + mode + '.json', { status, at: Date.now(), present, changed, states: rows.map(e => e.state),
    inventory: installed.map(r => r.status), scope: 'programma, file iniziali e History' });
  console.log(status, 'programma presente', present, 'file variati o mancanti', changed.length, 'eventi', rows.map(e => e.state));
  if (status !== 'RISCONTRO_OK') process.exitCode = 2;
}
try { collect(); } catch (error) {
  console.error('BLOCCATO', error.message);
  process.exitCode = 1;
}
