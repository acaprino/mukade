// The selected session and its pane (src/controller.ts) over a stand-in for the window's commands: the tab the person chose goes with
// the selection, a conversation is read once the selection rests on it, and a session that cannot be read shows its overview.
import { test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import type { SessionRow, TranscriptView } from '../src/types.ts';

// api.ts asks the page whether it runs in Tauri when it is loaded; the controller watches a live session with the window's timer.
(globalThis as { window?: unknown }).window ??= globalThis;
const { api } = await import('../src/api.ts');
const { Controller } = await import('../src/controller.ts');
const { shownTab } = await import('../src/state.ts');

const row = (id: string, more: Partial<SessionRow> = {}): SessionRow => ({ id, title: id, cwd: '/work', archived: false, path: `/store/${id}`, ...more });
const view = (id: string, total: number, turns: number): TranscriptView => ({
  meta: { harness: 'codex', version: '1', id, models: [], entries: total, branches: 1 },
  rows: [], total_turns: total, hidden_turns: turns === 0 ? 0 : Math.max(0, total - turns),
});

/** A window with three sessions, the last one unreadable, that keeps the ids whose conversation was read. */
async function opened(t: TestContext) {
  const read: string[] = [];
  const rows = [row('one', { updated: '2026-12-03' }), row('two', { updated: '2026-12-02' }), row('gone', { updated: '2026-12-01', unreadable: 'no file' })];
  t.mock.method(api, 'sessions', async () => rows.map((one) => ({ ...one })));
  t.mock.method(api, 'transcript', async (_key: string, id: string, turns: number) => { read.push(id); return view(id, 80, turns); });
  const c = new Controller();
  c.state.installations = [{ key: 'codex', harness: 'codex', label: 'Codex', store: '/store', scanned: false, count: 3 } as never];
  await c.pickInstallation('codex');
  t.after(() => c.pickInstallation('none').catch(() => {}));
  return { c, read, rows };
}
const rest = (ms = 260) => new Promise((resolve) => setTimeout(resolve, ms));

test('the overview is shown first and reads no conversation', async (t) => {
  const { c, read } = await opened(t);
  assert.equal(c.state.selected, 'one');
  assert.equal(shownTab(c.state), 'overview');
  c.pickSession('two');
  await rest();
  assert.deepEqual(read, []);
});

test('moving down the list with the conversation shown reads only the session it rests on', async (t) => {
  const { c, read } = await opened(t);
  c.setTab('conversation');
  await rest(0);
  assert.deepEqual(read, ['one']);
  c.pickSession('two');
  c.pickSession('one');
  c.pickSession('two');
  assert.equal(shownTab(c.state), 'conversation');
  await rest();
  assert.deepEqual(read, ['one', 'two']);
  assert.equal(c.state.reader?.id, 'two');
  assert.equal(c.state.reader?.reading, false);
});

test('raw and ask are about one session: another one shows its conversation', async (t) => {
  const { c } = await opened(t);
  c.setTab('ask');
  c.pickSession('two');
  assert.equal(shownTab(c.state), 'conversation');
  await rest();
  assert.equal(c.state.reader?.transcript?.total_turns, 80);
});

test('a session that cannot be read shows its overview, and the next one the tab that was chosen', async (t) => {
  const { c, read } = await opened(t);
  c.setTab('conversation');
  await rest(0);
  c.pickSession('gone');
  assert.equal(shownTab(c.state), 'overview');
  assert.equal(c.state.reader, null);
  c.setTab('raw');
  assert.equal(shownTab(c.state), 'overview');
  c.pickSession('two');
  assert.equal(shownTab(c.state), 'conversation');
  await rest();
  assert.deepEqual(read, ['one', 'two']);
});

test('another turn range keeps the turns and the questions until the new ones come', async (t) => {
  const { c } = await opened(t);
  c.setTab('conversation');
  await rest(0);
  const before = c.state.reader!;
  assert.equal(before.transcript?.hidden_turns, 30);
  const all = c.toggleTurns();
  assert.equal(c.state.reader?.reading, true);
  assert.equal(c.state.reader?.transcript, before.transcript);
  assert.equal(c.state.reader?.questions, before.questions);
  await all;
  assert.equal(c.state.reader?.transcript?.hidden_turns, 0);
});

test('where the list and the session take turns, D opens the overview and another folder leads back to the list', async (t) => {
  const { c } = await opened(t);
  c.singlePane = true;
  c.toggleOverview();
  assert.equal(c.state.sessionOpen, true);
  assert.equal(shownTab(c.state), 'overview');
  c.toggleOverview();
  assert.equal(shownTab(c.state), 'conversation');
  c.pickFolder('/work');
  assert.equal(c.state.sessionOpen, false);
});

test('a filter that hides the session keeps its draft and its answers', async (t) => {
  const { c } = await opened(t);
  c.setTab('ask');
  await rest(0);
  const thread = c.state.reader!.questions;
  thread.draft = 'Which tests passed?';
  c.setQuery('two');
  assert.equal(c.state.selected, 'two');
  c.setQuery('');
  c.pickSession('one');
  await rest();
  assert.equal(c.state.reader?.questions, thread);
});

test('a reload reads the conversation again, keeps its tab and moves no selection a ranked filter had found', async (t) => {
  const { c, read, rows } = await opened(t);
  c.setTab('ask');
  await rest(0);
  c.state.query = 'words of no title';
  c.showSessionHits(c.state.rows, c.state.query, [0]);
  rows[0]!.updated = '2026-12-04';
  await c.pickInstallation('codex', true);
  await rest(0);
  assert.equal(c.state.selected, 'one');
  assert.equal(shownTab(c.state), 'ask');
  assert.deepEqual(read, ['one', 'one']);
});

test('a session that can be read again after a reload shows its conversation', async (t) => {
  const { c, read, rows } = await opened(t);
  c.setTab('conversation');
  await rest(0);
  c.pickSession('gone');
  delete rows[2]!.unreadable;
  await c.pickInstallation('codex', true);
  await rest(0);
  assert.equal(shownTab(c.state), 'conversation');
  assert.deepEqual(read, ['one', 'gone']);
  assert.equal(c.state.reader?.id, 'gone');
});

test('Enter on a conversation already read reads it from the store and keeps the turns until then', async (t) => {
  const { c, read } = await opened(t);
  c.setTab('conversation');
  await rest(0);
  const before = c.state.reader!.transcript;
  c.openSession();
  assert.equal(c.state.reader!.transcript, before);
  await rest(0);
  assert.deepEqual(read, ['one', 'one']);
});

test('where the list and the session take turns, the installation chosen again leads to its list and a reload does not', async (t) => {
  const { c } = await opened(t);
  c.singlePane = true;
  c.setSessionOpen(true);
  await c.pickInstallation('codex', true);
  assert.equal(c.state.sessionOpen, true);
  await c.pickInstallation('codex');
  assert.equal(c.state.sessionOpen, false);
});

test('a conversation read for the person takes the focus only from where it was asked', async (t) => {
  const { c } = await opened(t);
  const body = { checkVisibility: () => true, matches: () => false };
  const row = { ...body }, field = { ...body, matches: () => true };
  const page = { body, activeElement: row, hidden: false };
  (globalThis as { document?: unknown }).document = page;
  t.after(() => { delete (globalThis as { document?: unknown }).document; });
  let focused = 0;
  c.focusReader = () => { focused += 1; };
  await c.openReader();
  await rest(10);
  assert.equal(focused, 1);
  t.mock.method(api, 'transcript', async (_key: string, id: string, turns: number) => { await rest(300); return view(id, 80, turns); });
  const reading = c.openReader();
  await rest(200);
  page.activeElement = field;
  await reading;
  await rest(10);
  assert.equal(focused, 1);
});

test('forgetFolder matches Windows scan entries across verbatim prefixes, slashes and casing', async (t) => {
  t.mock.method(api, 'installations', async () => ({ installations: [], scans: [] }));
  const c = new Controller();
  c.state.scan = ['\\\\?\\D:\\Boxes\\Portable-One\\', 'D:\\Boxes\\Keep'];
  await c.forgetFolder('d:/boxes/portable-one');
  assert.deepEqual(c.state.scan, ['D:\\Boxes\\Keep']);
});
