import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  feedErrorsOfCopies, formatBytes, formatSize, hasUpdateAvailable, keepLatestVersions, mergeInspectorRecord, registeredText, shortPartName,
  type InstallationDescription, type InstallationRecord,
} from '../src/finder.ts';

function record(overrides: Partial<InstallationRecord> = {}): InstallationRecord {
  return {
    target: 'claude_code', harness: 'claude_code', display: 'Claude Code', kind: 'system', bundled: false, method: 'native', name: 'Claude Code',
    folder: null, executable: { path: '/usr/local/bin/claude' }, version: '2.1.330', latest_version: null,
    home: { path: '/home/user/.claude', source: 'default', conflicts: [], exists: true, size_bytes: 2048, login_present: true },
    config: null, active: true, status: 'ok', origin: 'system', moved: false,
    ...overrides,
  };
}

test('an update is offered only for a newer version than the one installed', () => {
  const at = (version: string, latest: string) => record({ version, latest_version: latest });
  assert.equal(hasUpdateAvailable(at('2.1.332', '2.1.337')), true);
  assert.equal(hasUpdateAvailable(at('2.1.337', '2.1.337')), false);
  assert.equal(hasUpdateAvailable(at('2.1.341', '2.1.337')), false, 'a newer channel is not behind');
  assert.equal(hasUpdateAvailable(at('2.1.10', '2.1.9')), false, 'numbers, not text');
  assert.equal(hasUpdateAvailable(at('0.2.2-rc.5', '0.2.2')), true, 'a pre-release is before its release');
  assert.equal(hasUpdateAvailable(at('0.2.2', '0.2.2-rc.5')), false);
  assert.equal(hasUpdateAvailable(at('v0.23.5', '0.23.6')), true);
  assert.equal(hasUpdateAvailable(record({ version: null, latest_version: '1.0.0' })), false, 'no version, nothing to compare');
});

test('the details keep the latest version the list read, and follow the copy described', () => {
  const described: InstallationDescription = {
    schema: 'vago.description/1',
    installation: record({ latest_version: null }),
    inspection: { parts: [], credential_overrides: [], co_tenants: [], services: [], outside_writes: [] },
  };
  assert.equal(mergeInspectorRecord(record({ latest_version: '2.1.332' }), described)?.latest_version, '2.1.332');
  assert.equal(mergeInspectorRecord(record({ target: 'another' }), described)?.target, 'claude_code');
  assert.equal(mergeInspectorRecord(null, null), null);
});

test('an entry of a home is named by its path inside it, on Windows too', () => {
  assert.equal(shortPartName('C:\\Users\\Alice\\.pi\\agent\\tmp\\extensions', 'c:\\users\\alice\\.pi\\agent'), 'tmp/extensions');
  assert.equal(shortPartName('/home/alice/.claude/settings.json', '/home/alice/.claude'), 'settings.json');
  assert.equal(shortPartName('/elsewhere/cache', '/home/alice/.claude'), 'cache');
});

test('sizes are said in the unit that fits, and an approximate one says so', () => {
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(1536), '1.5 KB');
  assert.equal(formatBytes(3 * 1024 * 1024 * 1024), '3.0 GB');
  assert.equal(formatSize(1536, true), '≥ 1.5 KB');
});

test('a list read without the feeds keeps the latest version of the last check, harness by harness', () => {
  const checked = [record({ latest_version: '2.1.337' }), record({ target: 'codex', harness: 'codex', latest_version: null })];
  const again = [
    record(),
    record({ target: '/boxes/lab', kind: 'portable', name: 'lab' }),
    record({ target: 'codex', harness: 'codex' }),
  ];
  const kept = keepLatestVersions(again, checked);
  assert.deepEqual(kept.map((one) => one.latest_version), ['2.1.337', '2.1.337', null], 'a copy registered after the check has it too');
  assert.equal(hasUpdateAvailable(kept[0]!), true, 'the update stays offered');
  assert.equal(keepLatestVersions([record({ latest_version: '2.1.340' })], checked)[0]!.latest_version, '2.1.340', 'a fresh answer wins');
  assert.equal(again[0]!.latest_version, null, 'the list read is left as it was');
});

test('a feed that failed counts only for a harness with a copy on this computer', () => {
  const records = [record(), record({ target: 'hermes', harness: 'hermes', status: 'not_found' })];
  assert.deepEqual(feedErrorsOfCopies({ hermes: '403', claude_code: 'timeout' }, records), { claude_code: 'timeout' });
  assert.deepEqual(feedErrorsOfCopies({ hermes: '403', codex: '500' }, records), {});
});

test('what a folder scan registered is said, and an empty folder says nothing', () => {
  assert.equal(registeredText(0, 0, '/boxes'), null);
  assert.equal(registeredText(1, 1, '/boxes'), 'Registered 1 portable copy in /boxes');
  assert.equal(registeredText(3, 2, '/boxes'), 'Registered 2 of 3 portable copies in /boxes');
  assert.equal(registeredText(1, 0, '/boxes'), 'The portable copy in /boxes is already listed');
  assert.equal(registeredText(2, 0, '/boxes'), 'The 2 portable copies in /boxes are already listed');
});

import { actionsFor, installMethods, requestFor } from '../src/maintenance.ts';

test('installation, program and portable actions follow the selected copy', () => {
  const absent = record({ executable: null, method: 'none', status: 'not_found' });
  assert.deepEqual(actionsFor(absent), ['install', 'clean', 'reset', 'portable']);
  assert.deepEqual(installMethods('codex', true), ['standalone', 'npm']);
  assert.deepEqual(actionsFor(record({ bundled: true })), []);
  assert.deepEqual(actionsFor(record({ origin: 'mukade_sandbox' })), []);
  assert.deepEqual(actionsFor(record({ interrupted_operation: 'interrupted reset (stale lock)' })), ['recover']);
  assert.deepEqual(actionsFor(record({ method: 'unknown' })), ['clean', 'reset', 'portable']);
  const copy = record({ target: '/box', kind: 'portable', method: 'portable', folder: '/box' });
  assert.deepEqual(actionsFor(copy), ['update', 'repair', 'rollback', 'clean', 'reset', 'uninstall']);
  assert.deepEqual(requestFor(copy, 'reset', 'npm', '2.0.0', 'old folder'), { action: 'reset', target: '/box' });
  assert.deepEqual(requestFor(absent, 'portable', 'npm', ' 2.0.0 ', '/some folder'), {
    action: 'install', target: 'claude_code', portable: '/some folder', version: '2.0.0',
  });
  assert.deepEqual(requestFor(copy, 'recover', 'npm', '', ''), { action: 'recover', target: 'claude_code' });
});
