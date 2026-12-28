import { test } from 'node:test';
import assert from 'node:assert/strict';
import { collectScannedTargets, migrateLegacyScanFolders, pathKey, type FolderStorage } from '../src/state.ts';
import type { Found } from '../src/types.ts';

function memoryStorage(initial: Record<string, string> = {}, failWrites = false): { storage: FolderStorage; map: Map<string, string> } {
  const map = new Map<string, string>(Object.entries(initial));
  const storage: FolderStorage = {
    getItem: (key) => map.get(key) ?? null,
    setItem: (key, value) => {
      if (failWrites) throw new Error('QuotaExceededError');
      map.set(key, value);
    },
  };
  return { storage, map };
}

test('migrateLegacyScanFolders runs once and does not resurrect forgotten folders', () => {
  const { storage, map } = memoryStorage({ 'mukade.scan': JSON.stringify(['d:\\boxes\\claude-try']) });
  const first = migrateLegacyScanFolders(
    storage,
    'mukade.scan',
    'mukade.sandboxes_migrated',
    ['D:\\boxes\\claude-try\\', 'D:\\boxes\\codex-try'],
  );
  assert.equal(first.warning, null);
  assert.deepEqual(first.kept, ['d:\\boxes\\claude-try', 'D:\\boxes\\codex-try']);
  assert.equal(map.get('mukade.sandboxes_migrated'), '1');

  // User forgets both folders: a later startup must not re-add them.
  map.set('mukade.scan', '[]');
  const second = migrateLegacyScanFolders(
    storage,
    'mukade.scan',
    'mukade.sandboxes_migrated',
    ['D:\\boxes\\claude-try', 'D:\\boxes\\codex-try'],
  );
  assert.equal(second.warning, null);
  assert.deepEqual(second.kept, []);
});

test('migrateLegacyScanFolders surfaces storage write errors instead of swallowing them', () => {
  const { storage } = memoryStorage({}, true);
  const result = migrateLegacyScanFolders(
    storage,
    'mukade.scan',
    'mukade.sandboxes_migrated',
    ['D:\\boxes\\claude-try'],
  );
  assert.deepEqual(result.kept, ['D:\\boxes\\claude-try']);
  assert.match(result.warning ?? '', /could not be saved.*QuotaExceededError/);
});

test('migrateLegacyScanFolders says an unreadable sandboxes.json once, not at every start', () => {
  const { storage, map } = memoryStorage({ 'mukade.scan': JSON.stringify(['D:\\kept']) });
  const unreadable = 'Legacy sandboxes could not be migrated (D:\\mukade-data\\sandboxes.json: expected a JSON array). Use Scan folder to add them.';
  const first = migrateLegacyScanFolders(storage, 'mukade.scan', 'mukade.sandboxes_migrated', [], unreadable);
  assert.equal(first.warning, unreadable);
  assert.deepEqual(first.kept, ['D:\\kept']);
  assert.equal(map.get('mukade.sandboxes_migrated'), '1');

  const next = migrateLegacyScanFolders(storage, 'mukade.scan', 'mukade.sandboxes_migrated', [], unreadable);
  assert.equal(next.warning, null);
  assert.deepEqual(next.kept, ['D:\\kept']);
});

test('collectScannedTargets keeps portable folder roots and deduplicates across casing', () => {
  const found: Found[] = [
    // Matches standard store with different casing and slash direction: excluded.
    { harness: 'claude_code', store: 'c:/users/me/.claude/' },
    // Vago portable copy: must persist folder root so empty portables survive reload.
    { harness: 'claude_code', store: 'D:\\Portables\\claude-fresh\\home', folder: 'D:\\Portables\\claude-fresh', engine: 'D:\\Portables\\claude-fresh\\claude.exe' },
    // Same portable seen via lowercase path: deduplicated.
    { harness: 'claude_code', store: 'd:\\portables\\claude-fresh\\home', folder: 'd:\\portables\\claude-fresh\\' },
    // Plain store without folder root: persists store.
    { harness: 'opencode', store: 'D:\\Apps\\JanuraCode\\data\\share\\opencode\\opencode.db' },
  ];
  const { targets, fresh } = collectScannedTargets(
    found,
    ['C:\\Users\\me\\.claude'],
    ['d:\\apps\\januracode\\data\\share\\opencode\\opencode.db'],
  );
  assert.deepEqual(targets, [
    'D:\\Portables\\claude-fresh',
    'D:\\Apps\\JanuraCode\\data\\share\\opencode\\opencode.db',
  ]);
  assert.deepEqual(fresh, ['D:\\Portables\\claude-fresh']);
});

test('pathKey normalizes Windows casing, verbatim prefixes and trailing slashes without breaking POSIX root', () => {
  assert.equal(pathKey('D:/Portables/Box/'), 'd:\\portables\\box');
  assert.equal(pathKey('\\\\?\\D:\\Portables\\Box\\'), 'd:\\portables\\box');
  assert.equal(pathKey('//?/d:/portables/box/'), 'd:\\portables\\box');
  assert.equal(pathKey('\\\\?\\UNC\\Server\\Share\\Box\\'), '\\\\server\\share\\box');
  assert.equal(pathKey('/home/user/box/'), '/home/user/box');
  assert.equal(pathKey('/'), '/');
});
