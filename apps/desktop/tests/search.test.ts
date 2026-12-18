import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { GROUPS, passes } from '../src/chatmodel.ts';
import { SearchScope, entryDocument, eventDocument, roomDocument, sessionDocument } from '../src/search/client.ts';
import { DIM, Potion } from '../src/search/potion.ts';
import { SearchIndex } from '../src/search/rank.ts';
import { placed, visible } from '../src/tree.ts';
import type { ChatEvent, SessionRow } from '../src/types.ts';

test('BM25 favors focused matches and handles words in a different order', () => {
  const index = new SearchIndex([
    { text: 'open the full list and choose a public room for this long review' },
    { text: 'open a room' },
    { text: 'room open' },
    { text: 'other' },
  ]);
  assert.deepEqual(index.rank('room open'), [2, 1, 0]);
  assert.deepEqual(index.rank('"room open"'), [2]);
  assert.deepEqual(index.rank('  '), []);
  assert.deepEqual(index.rank('""'), []);
});

test('titles, IDs, options and paths are searchable without embeddings', () => {
  const index = new SearchIndex([
    { text: 'Résumé', extra: 'dcab0123-4f5b\nC:\\work\\logs' },
    { text: 'room id' },
    { heading: 'run --room-id RID', text: 'open the room' },
    { text: 'x'.repeat(9000) + ' a literal at the end' },
  ]);
  assert.deepEqual(index.rank('resume'), [0]);
  assert.deepEqual(index.rank('dcab0123'), [0]);
  assert.deepEqual(index.rank('C:\\work\\logs'), [0]);
  assert.deepEqual(index.rank('--room-id'), [2]);
  assert.deepEqual(index.rank('"literal at the end"'), [3]);
});

test('semantic matches need no common words and do not displace literal results', () => {
  const model = { encode(words: string[]) {
    const vector = new Float32Array(DIM);
    vector[words.some(w => ['car', 'automobile', '車'].includes(w)) ? 0 : 1] = 1;
    return vector;
  } };
  const index = new SearchIndex([{ text: 'car' }, { text: 'automobile' }, { text: 'building' }], model);
  assert.deepEqual(index.rank('automobile'), [1, 0]);
  assert.deepEqual(index.rank('車'), [0, 1]);
  assert.deepEqual(index.rank('"automobile"'), [1]);
  assert.deepEqual(index.rank('car-123'), []);
});

test('technical inflections do not affect quoted queries or short words', () => {
  const index = new SearchIndex([{ text: 'Subagents can read the thread' }, { text: 'word' }]);
  assert.deepEqual(index.rank('subagenti'), [0]);
  assert.deepEqual(index.rank('"subagenti"'), []);
  assert.deepEqual(index.rank('work'), []);
});

test('searching loaded turns includes tool text, names and identifiers', () => {
  const doc = entryDocument({ id: 'turn-5', index: 4, kind: 'step', blocks: [
    { role: 'assistant', text: 'Ready' }, { role: 'tool', name: 'Bash', text: 'cargo test' },
  ] });
  const index = new SearchIndex([doc]);
  for (const q of ['turn-5', 'Bash', 'cargo test', 'Ready']) assert.deepEqual(index.rank(q), [0]);
});

test('the session hierarchy and keyboard order use the same search hits', () => {
  const rows: SessionRow[] = ['root', 'child', 'sibling'].map(id => ({
    id, title: 'Topic ' + id, archived: false, path: id, cwd: '/code', parent: id === 'root' ? undefined : 'root',
  }));
  const hits = new Set(['child']);
  const list = placed(rows, null, 'query', hits);
  assert.deepEqual(list.map(p => p.row.id), ['root', 'child']);
  assert.deepEqual(visible(rows, null, 'query', new Set(['root']), hits), list);
  assert.deepEqual(placed(rows, '/elsewhere', 'query', hits), []);
  assert.deepEqual(new SearchIndex(rows.map(sessionDocument)).rank('/code'), [0, 1, 2]);
});

test('chat search composes with event type, sender and recipient filters', () => {
  const event: ChatEvent = { event_id: '13', room_id: 'room', kind: 'message', timestamp: '',
    actor: { type: 'member', member_id: 'lead', name: 'Lou', role: 'lead' },
    payload: { text: 'Ship the build' }, recipient_ids: ['worker'] };
  const filter = { kinds: GROUPS, members: ['worker'], events: new Set(['13']) };
  assert.ok(passes(event, filter, []));
  assert.ok(passes(event, { ...filter, members: ['lead'] }, []));
  assert.ok(!passes(event, { ...filter, events: new Set() }, []));
  assert.ok(!passes(event, { ...filter, kinds: ['signal'] }, []));
  assert.ok(!passes(event, { ...filter, members: ['other'] }, []));
  const index = new SearchIndex([eventDocument(event)]);
  assert.deepEqual(index.rank('build'), [0]);
  assert.deepEqual(index.rank('Lou'), [0]);
});

test('the client retains keyword search when the worker cannot start', () => {
  const search = new SearchScope();
  let called = false;
  search.search([{ text: 'foo' }, { text: 'bar' }], 'bar', reply => {
    called = true;
    assert.equal(reply.mode, 'lexical');
    assert.deepEqual(reply.hits, [1]);
  });
  assert.equal(called, true);
  search.clear();
});

test('invalid model headers are rejected', () => {
  assert.throws(() => new Potion(new ArrayBuffer(16)), /Unsupported/);
});

// A fresh checkout runs all the lightweight cases without fetching model weights.
const asset = new URL('../public/search/potion-128m.bin', import.meta.url);
if (existsSync(asset)) test('packaged Potion retrieves English content in multiple languages', () => {
  const model = new Potion(readFileSync(asset).buffer);
  const items = ['Manage agent roles and permissions', 'Delete a project', 'The dog is in the garden', 'Change a password'];
  const index = new SearchIndex(items.map(text => ({ text })), model);
  for (const [q, first] of [['permessi degli agenti', 0], ['eliminare un progetto', 1], ['el perro en el jardín', 2],
    ['犬', 2], ['パスワードを変更する', 3]] as const) {
    assert.equal(index.rank(q)[0], first, q);
  }
  assert.deepEqual(index.rank('"permessi degli agenti"'), []);
  const rooms = new SearchIndex(['hop-review', 'codex-code-mode'].map(name => roomDocument({ name, room_id: name })), model);
  assert.deepEqual(rooms.rank('revisione'), [0]);
  assert.deepEqual(rooms.rank('código'), [1]);
});
