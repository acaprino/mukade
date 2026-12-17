import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  feedErrorsOfCopies, formatBytes, formatSize, groupCopies, hasUpdateAvailable, isInstalled, isListed, isRunBy, keepLatestVersions,
  matchesFilter, mergeInspectorRecord, needsAttention, registeredText, scanNotice, shortPartName, updateOf,
  type CopyList, type InstallationDescription, type InstallationRecord, type ScanReport,
} from '../src/finder.ts';
import { portableFolders } from '../src/state.ts';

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

test('a scan that skipped a damaged marker says so, also when it registered nothing', () => {
  assert.equal(scanNotice({ found: [], added: 0, warnings: [] }, '/boxes'), null);
  assert.deepEqual(scanNotice({ found: [], added: 0 }, '/boxes'), null);
  const one = { origin: 'vago_portable', harness: 'claude_code', name: 'lab', folder: '/boxes/lab', home: '/boxes/lab/home', version: null, moved: false };
  assert.deepEqual(scanNotice({ found: [one], added: 1 }, '/boxes'), { text: 'Registered 1 portable copy in /boxes', error: false });
  assert.deepEqual(scanNotice({ found: [], added: 0, warnings: ['/boxes/bad/vago-portable.json: missing field `name`'] }, '/boxes'), {
    text: 'Skipped 1 unreadable or incompatible portable marker: /boxes/bad/vago-portable.json: missing field `name`', error: true,
  });
  assert.deepEqual(scanNotice({ found: [one], added: 1, warnings: ['a', 'b'] }, '/boxes'), {
    text: 'Registered 1 portable copy in /boxes. Skipped 2 unreadable or incompatible portable markers: a; b', error: true,
  });
});

test('a home a program left behind stays listed; an empty one does not', () => {
  const gone = record({ status: 'not_found', executable: null, version: null });
  assert.equal(isListed(gone), true);
  assert.equal(isListed({ ...gone, home: { ...gone.home, exists: false } }), false);
  assert.equal(isListed({ ...gone, home: { ...gone.home, exists: false, conflicts: [{ source: 'CLAUDE_CONFIG_DIR', path: '/x' }] } }), true);
  assert.equal(isInstalled(gone), false);
  assert.equal(isInstalled(record({ status: 'shadowed' })), true);
});

test('a copy needs attention when it is broken, gone, moved, left locked, unreadable or of two homes', () => {
  assert.equal(needsAttention(record()), false);
  for (const overrides of [
    { status: 'broken' }, { status: 'missing' }, { moved: true }, { interrupted_operation: 'update' }, { marker_error: 'bad' },
  ] as Partial<InstallationRecord>[]) assert.equal(needsAttention(record(overrides)), true, JSON.stringify(overrides));
  assert.equal(needsAttention(record({ home: { ...record().home, conflicts: [{ source: 'env', path: '/x' }] } })), true);
});

test('the copy Mukade runs is the one whose program is its binary, on Windows whatever the case', () => {
  const on = (binary?: string, resolved_binary?: string) => ({ status: 'installed' as const, binary, resolved_binary });
  assert.equal(isRunBy(record(), on('/usr/local/bin/claude')), true);
  assert.equal(isRunBy(record(), on('/opt/claude')), false);
  assert.equal(isRunBy(record(), on()), false);
  assert.equal(isRunBy(record({ executable: { path: 'C:\\Users\\Me\\npm\\claude.cmd' } }), on('c:\\users\\me\\npm\\claude.cmd')), true);
  assert.equal(isRunBy(record({ executable: null }), on('/usr/local/bin/claude')), false);
  // A PATH entry that is a link: `vago` names the program it leads to, Mukade says both.
  const linked = record({ executable: { path: '/home/me/.local/share/claude/versions/2.1.330' } });
  assert.equal(isRunBy(linked, on('/home/me/.local/bin/claude', '/home/me/.local/share/claude/versions/2.1.330')), true);
  assert.equal(isRunBy(linked, on('/home/me/.local/bin/claude')), false);
  // A variable naming a file that is not there runs nothing.
  assert.equal(isRunBy(record(), { status: 'unusable', binary: '/usr/local/bin/claude' }), false);
});

test('the update of a card is the binary Mukade runs against the latest version, not a bundled copy', () => {
  const records = [record({ version: '2.1.348', latest_version: '2.1.348' }), record({ target: 'vscode', bundled: true, version: '2.0.0', latest_version: '2.1.348' })];
  assert.equal(updateOf('2.1.348', records), null, 'an old bundled copy does not raise the card');
  assert.equal(updateOf('2.1.300', records), '2.1.348');
  assert.equal(updateOf(undefined, records), null);
  assert.equal(updateOf('2.1.300', [record()]), null, 'no check, no update');
});

test('copies of a harness without a card are grouped, those the finder could not name under Other portable copies', () => {
  const records = [
    record(),
    record({ target: '/boxes/x', harness: 'unknown', display: 'unknown', kind: 'portable', name: 'x', status: 'broken' }),
    record({ target: 'future', harness: 'future_cli', display: 'Future CLI' }),
    record({ target: 'gone', harness: 'future_cli', display: 'Future CLI', status: 'not_found', home: { ...record().home, exists: false } }),
  ];
  assert.deepEqual(groupCopies(records, new Set(['claude_code'])).map((group) => [group.harness, group.display, group.records.length]), [
    ['unknown', 'Other portable copies', 1], ['future_cli', 'Future CLI', 1],
  ]);
  assert.equal(groupCopies(records, new Set()).length, 3, 'without the inventory every harness has its group');
});

test('the filter finds a copy by its harness, method, version or path, whatever the case', () => {
  const lab = record({ target: '/boxes/lab', kind: 'portable', name: 'lab', folder: '/boxes/lab', method: 'npm' });
  for (const query of ['', '  ', 'CLAUDE', 'npm', '2.1.330', '/boxes', 'lab', '.claude']) assert.equal(matchesFilter(lab, query), true, query);
  assert.equal(matchesFilter(lab, 'codex'), false);
});

test('the portable folders a scan found are registered once each', () => {
  assert.deepEqual(portableFolders([
    { harness: 'claude_code', store: '/a/tmp/cp/home/.claude', folder: '/a/tmp/cp' },
    { harness: 'claude_code', store: '/a/tmp/cp/home/.claude/projects', folder: '/a/tmp/cp/' },
    { harness: 'codex', store: '/a/.codex' },
    { harness: 'pi', store: 'D:\\x\\home\\.pi', folder: 'D:\\X' },
    { harness: 'pi', store: 'D:\\x\\home2\\.pi', folder: 'd:\\x' },
  ]), ['/a/tmp/cp', 'D:\\X']);
});

// What the real `vago` answers (apps/desktop/tests/fixtures, kept equal to it by the window's Rust test
// `the_real_vago_answers_with_the_fields_the_page_reads`), read as the page reads it.
const fixture = (name: string) => JSON.parse(readFileSync(new URL(`./fixtures/vago-${name}.json`, import.meta.url), 'utf8'));

/** The fields of a record the page reads, with the type of each (`?` when it may be null). */
const RECORD: Record<string, string> = {
  target: 'string', harness: 'string', display: 'string', kind: 'string', bundled: 'boolean', method: 'string', name: 'string',
  folder: 'string?', executable: 'object?', version: 'string?', home: 'object', config: 'object?', active: 'boolean', status: 'string',
  origin: 'string', moved: 'boolean',
};
const HOME: Record<string, string> = { path: 'string?', source: 'string', conflicts: 'array', exists: 'boolean', size_bytes: 'number', login_present: 'boolean' };

function assertShape(value: Record<string, unknown>, shape: Record<string, string>, what: string): void {
  for (const [key, type] of Object.entries(shape)) {
    const field = value[key];
    const kind = Array.isArray(field) ? 'array' : field === null ? 'null' : typeof field;
    assert.ok(kind === type.replace('?', '') || (type.endsWith('?') && kind === 'null'), `${what}.${key}: ${kind}, not ${type}`);
  }
}

test('the page reads what the real vago lists, describes and scans', () => {
  const list = fixture('list') as CopyList;
  assert.equal(list.schema, 'vago.installations/1');
  for (const one of list.installations) {
    assertShape(one as unknown as Record<string, unknown>, RECORD, one.target);
    assertShape(one.home as unknown as Record<string, unknown>, HOME, `${one.target}.home`);
    if (one.executable) assert.equal(typeof one.executable.path, 'string');
  }
  const system = list.installations.find((one) => one.target === 'claude_code')!;
  assert.equal(isInstalled(system), true);
  assert.equal(isRunBy(system, { status: 'installed', binary: '/scratch/bin/claude' }), true);
  assert.equal(list.installations.filter(isListed).length, 2, 'Claude Code and its portable copy; the harnesses not found have no home');

  const description = fixture('describe') as InstallationDescription;
  assert.equal(description.schema, 'vago.description/1');
  assertShape(description.installation as unknown as Record<string, unknown>, RECORD, 'describe');
  for (const key of ['parts', 'credential_overrides', 'co_tenants', 'services', 'outside_writes'] as const) {
    assert.ok(Array.isArray(description.inspection[key]), key);
  }
  for (const part of description.inspection.parts) assertShape(part as unknown as Record<string, unknown>, { path: 'string', kind: 'string', disposable: 'boolean', verified: 'boolean', exists: 'boolean', size_bytes: 'number' }, 'part');
  const lab = keepLatestVersions(list.installations, [{ ...system, latest_version: '2.1.340' }]).find((one) => one.target === description.installation.target)!;
  const merged = mergeInspectorRecord(lab, description)!;
  assert.equal(merged.latest_version, '2.1.340', 'the details keep the latest version of the list');
  assert.equal(merged.home.path, description.installation.home.path);
  assert.equal(shortPartName(description.inspection.parts[0]!.path, merged.home.path), '.credentials.json');

  const scan = fixture('scan') as ScanReport;
  assert.equal(scan.schema, 'vago.scan/1');
  assert.deepEqual(scanNotice(scan, '/scratch/box'), {
    text: 'Registered 1 portable copy in /scratch/box. Skipped 1 unreadable or incompatible portable marker: /scratch/box/bad/vago-portable.json: missing field `name` at line 1 column 113',
    error: true,
  });
});
