// A narrow local adapter for the finder commands used in the Hermes regression.
// The app's other commands stay on its dev mock. No arbitrary argv from the page.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

export function lab() {
  assert.equal(process.platform, 'linux', 'La prova con Vago richiede Linux e un eseguibile di prova');
  const vago = realpathSync(resolve(process.env.VAGO_QA || 'target/debug/vago'));
  const root = mkdtempSync(join(realpathSync(tmpdir()), 'mukade-qa-'));
  const home = join(root, 'Città di prova');
  const profile = join(home, '.hermes');
  const launcher = join(profile, 'bin', 'hermes');
  const log = join(root, 'calls');
  const env = {
    PATH: dirname(launcher), HOME: home, HERMES_HOME: profile,
    VAGO_PORTABLES_FILE: join(root, 'data', 'portables.json'), QA: root,
  };
  const dispose = () => rmSync(root, { force: true, recursive: true });
  const files = ['config.yaml', '.env', 'state.db', 'sessions/a', 'logs/b', 'cron/c', 'profiles/B/state.db'];
  const retained = () => {
    for (const name of files) assert.equal(readFileSync(join(profile, name), 'utf8'), 'QA ' + name);
  };
  function run(...args) {
    try {
      return JSON.parse(execFileSync(vago, args, { env, cwd: root, timeout: 10000, stdio: ['ignore', 'pipe', 'pipe'] }));
    } catch (e) {
      throw Error(e.stderr?.toString().trim() || e.message);
    }
  }
  const history = () => run('history', '--json').entries;
  const list = () => run('list', 'hermes', '--json');
  const calls = () => existsSync(log) ? readFileSync(log, 'utf8').trimEnd().split('\n') : [];
  let reviewed;
  function finder(command, args) {
    if (command === 'finder_list') return list();
    if (command === 'finder_history') return { entries: history() };
    if (command === 'finder_describe') {
      assert.equal(args.target, 'hermes');
      return run('describe', '--json', '--', 'hermes');
    }
    assert.equal(command, 'finder_operation');
    const { confirm, ...request } = args.operation;
    assert.deepEqual(request, { action: 'uninstall', target: 'hermes' });
    if (confirm === undefined) {
      const result = run('uninstall', '--json', '--dry-run', '--', 'hermes');
      assert.equal(result.plan.executable, launcher);
      assert.equal(result.plan.home, profile);
      assert.equal(result.plan.method, 'script');
      assert.equal(result.applied, false);
      assert.match(result.id, /^[a-f0-9]{64}$/);
      reviewed = result.id;
      return result;
    }
    assert.ok(reviewed && confirm === reviewed, 'Piano non esaminato');
    reviewed = undefined;
    return run('uninstall', '--json', '--confirm', confirm, '--', 'hermes');
  }
  try {
    mkdirSync(join(root, 'data'));
    mkdirSync(dirname(launcher), { recursive: true });
    mkdirSync(join(profile, 'hermes-agent', '.git'), { recursive: true });
    for (const name of files) {
      const path = join(profile, name);
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, 'QA ' + name);
    }
    writeFileSync(launcher, `#!/bin/sh
set -eu
[ "$0" = "$QA/Città di prova/.hermes/bin/hermes" ] || exit 89
[ "$HERMES_HOME" = "$QA/Città di prova/.hermes" ] || exit 90
if [ "$1" = --version ]; then echo "Hermes Agent v0.23.1"; exit 0; fi
[ "$1" = uninstall ] || exit 91
echo "$*" >> "$QA/calls"
if [ "$#" = 1 ]; then echo "Select option [1/2/3]: Cancelled."; exit 0; fi
[ "$#" = 2 ] && [ "$2" = --yes ] || exit 92
if [ ! -f "$QA/skip-removal" ]; then /usr/bin/unlink "$0"; fi
`, { mode: 0o700 });
    assert.equal(list().installations[0]?.executable?.path, launcher);
    const connect = async page => {
      await page.exposeFunction('qaFinder', finder);
      await page.route('**/src/mock.ts', route => route.fulfill({
        contentType: 'application/javascript',
        body: `import {answer as mock} from '/src/mock.ts?original';
          export function answer(command, args = {}) {
            return ['finder_list', 'finder_describe', 'finder_operation', 'finder_history'].includes(command)
              ? window.qaFinder(command, args) : mock(command, args);
          }`,
      }));
    };
    return { connect, dispose, profile, launcher, history, retained, list, calls,
      skip: () => writeFileSync(join(root, 'skip-removal'), ''),
      replace: () => appendFileSync(launcher, '\n# new version\n') };
  } catch (e) {
    dispose();
    throw e;
  }
}

export const vagoSteps = [
  ['la copia di sistema Hermes di prova trovata da Vago in una Home isolata', async ({ page }) => {
    for (const name of ['Harnesses', 'All copies']) await page.getByRole('button', { name, exact: true }).click();
    await page.getByRole('row', { name: /Hermes Agent/ }).click();
  }],
  ['il piano indica il programma e il profilo Hermes di prova', async ({ page, lab }) => {
    const plan = page.getByRole('dialog');
    await plan.getByText(lab.profile, { exact: true }).first().waitFor();
    await plan.getByText(lab.launcher, { exact: true }).first().waitFor();
    await plan.getByText(/Profile data will stay on disk/).waitFor();
  }],
  ['il pulsante di conferma è disponibile ma il disinstallatore non è partito', async ({ page, lab }) => {
    await page.getByRole('button', { name: 'Uninstall Hermes Agent', disabled: false }).waitFor();
    assert.deepEqual(lab.calls(), []);
    assert.ok(existsSync(lab.launcher));
  }],
  ['il programma è ancora presente senza richieste di disinstallazione né voci in History', ({ lab }) => {
    assert.ok(existsSync(lab.launcher));
    assert.deepEqual(lab.calls(), []);
    assert.deepEqual(lab.history(), []);
  }],
  ['Vago ha eseguito una sola volta "uninstall --yes" nella Home scelta', ({ lab }) =>
    assert.deepEqual(lab.calls(), ['uninstall --yes'])],
  ['il programma è assente dal disco e la riga Hermes indica "Home only"', async ({ page, lab }) => {
    assert.ok(!existsSync(lab.launcher));
    const [row] = lab.list().installations;
    assert.ok(!row.executable && row.home.exists && row.status === 'not_found');
    await page.getByRole('row', { name: /Hermes Agent/ }).getByText('Home only', { exact: true }).waitFor();
  }],
  ['History registra una sola operazione completata', ({ lab }) => {
    assert.deepEqual(lab.history().filter(r => r.state !== 'step').map(r => r.state), ['completed', 'started']);
  }],
  ['i file sintetici di Hermes sono identici a quelli iniziali', ({ lab }) => lab.retained()],
  ['il disinstallatore di prova termina con codice zero lasciando il programma', ({ lab }) => lab.skip()],
  ['il programma è presente e History registra un fallimento senza completamento', ({ lab }) => {
    assert.ok(existsSync(lab.launcher));
    assert.deepEqual(lab.history().filter(r => r.state !== 'step').map(r => r.state), ['failed', 'started']);
  }],
  ["una nuova versione del programma di prova al posto di quella del piano", ({ lab }) => lab.replace()],
];
