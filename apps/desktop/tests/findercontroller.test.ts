// The harness finder's state (src/findercontroller.ts) over a stand-in for the window's commands: a later answer wins, a copy
// that goes is no longer selected, a scan says what it skipped, and a check of the feeds says what it found.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { CopyList, InstallationDescription, InstallationRecord, ScanReport } from '../src/finder.ts';

// api.ts asks the page whether it runs in Tauri when it is loaded.
(globalThis as { window?: unknown }).window ??= globalThis;
const { api } = await import('../src/api.ts');
const { FinderController } = await import('../src/findercontroller.ts');

function record(overrides: Partial<InstallationRecord> = {}): InstallationRecord {
  return {
    target: 'claude_code', harness: 'claude_code', display: 'Claude Code', kind: 'system', bundled: false, method: 'native', name: 'Claude Code',
    folder: null, executable: { path: '/usr/local/bin/claude' }, version: '2.1.330', latest_version: null,
    home: { path: '/home/user/.claude', source: 'default', conflicts: [], exists: true, size_bytes: 2048, login_present: true },
    config: null, active: true, status: 'ok', origin: 'system', moved: false,
    ...overrides,
  };
}

const list = (installations: InstallationRecord[], more: Partial<CopyList> = {}): CopyList => ({ schema: 'vago.installations/1', installations, ...more });

function described(installation: InstallationRecord): InstallationDescription {
  return {
    schema: 'vago.description/1', installation,
    inspection: { parts: [], credential_overrides: [], co_tenants: [], services: [], outside_writes: [] },
  };
}

/** A promise the test settles when it wants. */
function later<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => { resolve = done; });
  return { promise, resolve };
}

/** The finder with a stand-in app that keeps what it was told. */
function finder() {
  const said: { text: string; error: boolean }[] = [];
  const jobs: (string | null)[] = [];
  const app = { report: (text: string, error = false) => { said.push({ text, error }); }, setJob: (label: string | null) => { jobs.push(label); } };
  api.finderStartup = async () => ({ cli_path: '/opt/mukade/vago', identity: { name: 'vago', version: '0.1.7', target: 'x86_64-unknown-linux-gnu' } });
  return { controller: new FinderController(app), said, jobs };
}

test('a list that answers after a later one is dropped', async () => {
  const { controller } = finder();
  const first = later<CopyList>();
  const second = later<CopyList>();
  const answers = [first.promise, second.promise];
  api.finderList = () => answers.shift()!;
  const one = controller.refresh();
  const two = controller.refresh();
  second.resolve(list([record({ version: '2.1.340' })]));
  await two;
  first.resolve(list([record({ version: '2.1.300' })]));
  await one;
  assert.equal(controller.records[0]!.version, '2.1.340');
  assert.equal(controller.status, 'ready');
});

test('a copy that is no longer listed is no longer selected, and one that stays is inspected again', async () => {
  const { controller } = finder();
  const lab = record({ target: '/boxes/lab', kind: 'portable', name: 'lab' });
  api.finderList = async () => list([record(), lab]);
  let described_ = 0;
  api.finderDescribe = async (target) => { described_ += 1; return described(target === lab.target ? lab : record()); };
  await controller.refresh();
  controller.select(lab.target);
  await new Promise((done) => setTimeout(done, 0));
  assert.equal(controller.description?.installation.target, lab.target);
  await controller.refresh();
  await new Promise((done) => setTimeout(done, 0));
  assert.equal(controller.selected, lab.target);
  assert.equal(described_, 2, 'what describe said may be stale: it is asked again');
  api.finderList = async () => list([record()]);
  await controller.refresh();
  assert.equal(controller.selected, null);
  assert.equal(controller.selectedRecord, null);
});

test('the details of a copy chosen before are dropped when they answer after those of the copy chosen now', async () => {
  const { controller } = finder();
  const lab = record({ target: '/boxes/lab', kind: 'portable', name: 'lab' });
  api.finderList = async () => list([record(), lab]);
  await controller.refresh();
  const slow = later<InstallationDescription>();
  api.finderDescribe = (target) => (target === 'claude_code' ? slow.promise : Promise.resolve(described(lab)));
  controller.select('claude_code');
  controller.select(lab.target);
  await new Promise((done) => setTimeout(done, 0));
  slow.resolve(described(record()));
  await new Promise((done) => setTimeout(done, 0));
  assert.equal(controller.description?.installation.target, lab.target);
  assert.equal(controller.describeStatus, 'ready');
});

test('a scan says what it registered and what it skipped, and the page reads the copies again', async () => {
  const { controller, said } = finder();
  let lists = 0;
  api.finderList = async () => { lists += 1; return list([record()]); };
  const asked: string[][] = [];
  const report: ScanReport = { schema: 'vago.scan/1', scanned_folders: [], found: [], added: 0, registry_path: null, warnings: ['/boxes/bad/vago-portable.json: missing field `name`'] };
  api.finderScan = async (folders) => { asked.push(folders); return report; };
  await controller.register([], '/boxes');
  assert.deepEqual(asked, [], 'no folder, no scan');
  await controller.register(['/boxes', '/boxes/tmp/cp'], '/boxes');
  assert.deepEqual(asked, [['/boxes', '/boxes/tmp/cp']]);
  assert.deepEqual(said, [{ text: 'Skipped 1 unreadable or incompatible portable marker: /boxes/bad/vago-portable.json: missing field `name`', error: true }]);
  assert.equal(lists, 0, 'a page never opened is not read');
  await controller.refresh();
  await controller.register(['/boxes'], '/boxes');
  assert.equal(lists, 2);
});

test('a check of the feeds names the job while it runs, then says what it found', async () => {
  const { controller, said, jobs } = finder();
  const codex = record({ target: 'codex', harness: 'codex', display: 'Codex CLI', version: '0.40.0' });
  api.finderList = async (checkUpdates) => list([record({ latest_version: checkUpdates ? '2.1.330' : null }), codex]);
  await controller.refresh(true);
  assert.deepEqual(said.pop(), { text: 'Every harness found is up to date', error: false });
  assert.deepEqual(jobs, ['Asking the release feeds for the latest versions…', null]);
  assert.ok(controller.checkedAt);
  api.finderList = async () => list([record({ latest_version: '2.1.340' }), codex], { update_errors: { codex: 'curl: (6) Could not resolve host' } });
  await controller.refresh(true);
  assert.deepEqual(said.pop(), { text: '1 update available, but the release feed of Codex CLI could not be read', error: true });
  assert.deepEqual(controller.updateErrors, { codex: 'curl: (6) Could not resolve host' });
  api.finderList = async () => list([record(), codex], { update_errors: { codex: 'timeout' } });
  await controller.refresh(true);
  assert.deepEqual(said.pop(), { text: 'Updates not checked: the release feed of Codex CLI could not be read', error: true });
  await controller.refresh();
  assert.equal(said.length, 0, 'a plain reading says nothing');
  assert.deepEqual(controller.updateErrors, { codex: 'timeout' }, 'only a check asks the feeds');
});

test('a check that a plain reading takes the place of leaves no job behind', async () => {
  const { controller, said, jobs } = finder();
  const check = later<CopyList>();
  api.finderList = (checkUpdates) => (checkUpdates ? check.promise : Promise.resolve(list([record()])));
  const checking = controller.refresh(true);
  await controller.refresh();
  check.resolve(list([record({ latest_version: '2.1.340' })]));
  await checking;
  assert.deepEqual(jobs, ['Asking the release feeds for the latest versions…', null]);
  assert.equal(controller.checkingUpdates, false);
  assert.equal(said.length, 0, 'the check that was dropped says nothing');
});

test('a list that fails is said when it was a check, and the finder answers About once', async () => {
  const { controller, said } = finder();
  api.finderList = async () => { throw { kind: 'not_found', message: 'vago is missing' }; };
  await controller.refresh();
  assert.equal(controller.status, 'error');
  assert.equal(said.length, 0);
  await controller.refresh(true);
  assert.deepEqual(said, [{ text: 'vago is missing', error: true }]);
  assert.equal(controller.startup?.identity.version, '0.1.7');
  let asked = 0;
  api.finderStartup = async () => { asked += 1; throw { kind: 'failed', message: 'no' }; };
  await controller.identify();
  assert.equal(asked, 0, 'known already');
});
