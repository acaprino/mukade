// Shortcuts, copy selection, permission defaults and project history without a window or CLI.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { COMMANDS } from '../src/keys.ts';
import type { InstallationRecord } from '../src/finder.ts';
import type { Installation } from '../src/types.ts';
import {
  initialCopy, launches, projectSessions, sessionTarget, readLaunchPreferences, recentFolders, recordLaunch, runnable, saveLaunchPreferences, selectedFlags,
  type LaunchPreferences,
} from '../src/quicklaunch.ts';

const empty = (): LaunchPreferences => ({ defaults: {}, targets: {}, history: [] });
const copy = (harness: string, target = harness): InstallationRecord => ({
  target, harness, display: harness, kind: target === harness ? 'system' : 'portable', bundled: false, method: 'npm',
  name: harness, folder: null, executable: { path: '/bin/' + harness }, version: null,
  home: { path: '/profile', source: 'default', conflicts: [], exists: true, size_bytes: 0, login_present: false },
  config: null, active: target === harness, status: 'ok', origin: 'system', moved: false,
});
const installation = (harness: string, cwd: string, at: number): Installation => ({
  key: harness + cwd, harness, label: harness, scanned: false, destination: true, count: 1, recent_folders: [{ cwd, at }],
});

test('quick launch keys keep a stable order across installations and missing copies', () => {
  const keys = COMMANDS.filter(c => c.id.startsWith('quick-launch'));
  assert.deepEqual(keys.map(c => c.keys), ['Ctrl+Shift+N', 'Alt+1', 'Alt+2', 'Alt+3', 'Alt+4', 'Alt+5', 'Alt+6', 'Alt+7']);
  assert.deepEqual(launches.map(s => s.id), ['claude_code', 'codex', 'opencode', 'pi', 'hermes', 'deepseek_harness', 'antigravity']);
  assert.ok(keys.every(c => c.view === 'always'));
});

test('only independent, runnable copies can be chosen and explicit selections never silently change', () => {
  const active = copy('codex');
  const box = copy('codex', '/boxes/lab');
  const saved = recordLaunch(empty(), box, '/project');
  const copies = [copy('pi'), box, active];
  assert.ok(copies.every(runnable));
  for (const invalid of [{ bundled: true }, { executable: null }, { status: 'broken' }, { origin: 'mukade_sandbox' },
    { marker_error: 'broken' }, { interrupted_operation: 'reset' }, { home: { ...box.home, unreadable_sources: ['settings'] } }]) {
    assert.equal(runnable({ ...box, ...invalid }), false);
  }
  assert.equal(runnable(copy('antigravity_ide')), false);
  assert.equal(initialCopy(copies, empty(), 'codex'), active);
  assert.equal(initialCopy(copies, saved), box);
  assert.equal(initialCopy(copies, saved, 'codex', active.target), active);
  assert.equal(initialCopy(copies, saved, 'hermes'), undefined);
  assert.equal(initialCopy(copies, saved, 'codex', '/boxes/missing'), undefined);
});

test('recents merge visits and stores, filter before deduplication and respect path case on Unix', () => {
  const stores = [
    installation('codex', 'C:/Work/Repo', 1), installation('claude_code', 'c:\\work\\repo\\', 4),
    installation('codex', '/project', 2), installation('codex', '/Project', 3), installation('codex', '', 8),
  ];
  const saved = recordLaunch(empty(), copy('pi'), '/project/', 5);
  assert.deepEqual(recentFolders(stores, saved.history), ['/project/', 'c:\\work\\repo\\', '/Project']);
  assert.deepEqual(recentFolders(stores, saved.history, 'codex'), ['/Project', '/project', 'C:/Work/Repo']);
  assert.deepEqual(recentFolders(stores, saved.history, 'pi'), ['/project/']);
  assert.deepEqual(recentFolders(stores, saved.history, 'hermes'), []);
});

test('each harness keeps its own last 20 unique launches including shared paths', () => {
  let prefs = recordLaunch(empty(), copy('pi'), '/0', 1);
  for (let i = 0; i < 30; i++) prefs = recordLaunch(prefs, copy('codex'), '/' + i, 2 + i);
  prefs = recordLaunch(prefs, copy('codex'), '/12/', 40);
  assert.equal(prefs.history.length, 21);
  assert.deepEqual(recentFolders([], prefs.history, 'pi'), ['/0']);
  assert.deepEqual(recentFolders([], prefs.history, 'codex').slice(0, 3), ['/12/', '/29', '/28']);
  assert.equal(recentFolders([], prefs.history).length, 20);
});

test('preferences reload per harness, reject invalid combinations and never enable flags implicitly', t => {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  t.after(() => {
    if (original) Object.defineProperty(globalThis, 'localStorage', original);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  });
  let raw = 'invalid JSON';
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
    getItem: () => raw, setItem: (_key: string, text: string) => { raw = text; },
  } });
  assert.deepEqual(readLaunchPreferences(), empty());
  const prefs = recordLaunch(empty(), copy('codex'), '/work', 22);
  prefs.defaults = { codex: ['yolo', 'no-alt-screen'], claude_code: ['dangerously-skip-permissions'] };
  assert.ok(saveLaunchPreferences(prefs));
  assert.deepEqual(readLaunchPreferences(), prefs);
  const codex = launches.find(spec => spec.id === 'codex')!;
  assert.deepEqual(selectedFlags(codex, prefs.defaults.codex).flatMap(flag => flag.args), ['--yolo', '--no-alt-screen']);
  for (const ids of [null, 'yolo', ['yolo', 'yolo'], ['read-only', 'yolo'], ['yolo', 'unknown'], prefs.defaults.claude_code]) {
    assert.deepEqual(selectedFlags(codex, ids), []);
  }
  raw = JSON.stringify({ history: [null, {}], defaults: { codex: ['yolo', 'workspace-write'] } });
  assert.deepEqual(readLaunchPreferences(), empty());
});

test('pins keep an exact installation and options independent of the current defaults', t => {
  const prior = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  t.after(() => {
    if (prior) Object.defineProperty(globalThis, 'localStorage', prior);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  });
  const pin = { label: 'Review', harness: 'codex', target: '/portable', cwd: '/work', flags: ['read-only'] };
  const raw = JSON.stringify({
    defaults: { codex: ['yolo'] },
    pins: { F2: pin, F3: { ...pin, flags: ['unknown'] }, F4: { ...pin, flags: ['yolo', 'read-only'] }, F5: pin },
  });
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: () => raw } });
  const saved = readLaunchPreferences();
  assert.deepEqual(saved.pins, { F2: pin });
  assert.deepEqual(saved.defaults, { codex: ['yolo'] });
  assert.equal(initialCopy([copy('codex')], saved, pin.harness, pin.target), undefined);
});

test('project sessions use readable timestamps and match only a known store for the chosen copy', () => {
  const system = { ...installation('codex', '/work', 4), key: 'codex' };
  const portable = { ...system, key: 'codex@/profile', store: '/profile', scanned: true };
  system.recent_folders = [
    { cwd: '/work', at: 4, session: { id: 'same-id', at: 2 } },
    { cwd: '/work', at: 9, session: null },
    { cwd: '/different', at: 8, session: { id: 'other', at: 8 } },
  ];
  portable.recent_folders = [{ cwd: '/work/', at: 3, session: { id: 'same-id', at: 3 } }];
  const stores = [system, portable];
  assert.deepEqual(projectSessions(stores, '/work').map(item => item.store.key), [portable.key, system.key]);
  assert.deepEqual(projectSessions(stores, '/Work'), []);
  assert.equal(sessionTarget(stores, copy('codex')), system);
  assert.equal(sessionTarget(stores, copy('codex', '/portable')), portable);
  assert.equal(sessionTarget([system], copy('codex', '/portable')), undefined);
  assert.equal(sessionTarget([{ ...portable, store: '/profile-old' }], copy('codex', '/portable')), undefined);
});
