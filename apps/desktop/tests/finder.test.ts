import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  formatBytes, formatSize, hasUpdateAvailable, mergeInspectorRecord, shortPartName, type InstallationDescription, type InstallationRecord,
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
