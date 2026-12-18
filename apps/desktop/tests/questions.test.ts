import { test } from 'node:test';
import assert from 'node:assert/strict';
import { excerpt, Questions } from '../src/questions.ts';
import type { EntryView } from '../src/types.ts';

test('Ask scopes context to visible dialogue in the selected turns, excluding every non-dialogue block', () => {
  const entries: EntryView[] = [
    { id: 'a', index: 0, kind: 'user', blocks: [{ role: 'user', text: 'first' }] },
    { id: 'b', index: 1, kind: 'user', blocks: [{ role: 'user', text: 'next' }, { role: 'attachment', text: 'file' }] },
    { id: 'c', index: 2, kind: 'step', blocks: [
      { role: 'tool', text: 'command' }, { role: 'result', text: 'output' }, { role: 'error', text: 'failure' },
      { role: 'reasoning', text: 'private' }, { role: 'assistant', text: 'last', cut: true },
    ] },
  ];
  assert.equal(excerpt(entries, 1), 'user: next\n\nassistant: last…');
  assert.match(excerpt(entries, 2), /^user: first/);
  entries[1].blocks[0].text = 'x'.repeat(65000);
  assert.ok(excerpt(entries, 2).length <= 16000);
  entries[1].blocks[0].text = '🟢'.repeat(16000);
  assert.ok(excerpt(entries, 2).isWellFormed());
  assert.equal(excerpt(entries, 0), '');
});

test('review freezes a prompt, denial restores it, and double approval sends it only once', async () => {
  const thread = new Questions();
  thread.review('pi', 'Pi', 'Check this', 'excerpt');
  thread.cancel();
  let calls = 0;
  let received = '';
  const consult = async (harness: string, prompt: string) => {
    calls++;
    assert.equal(harness, 'pi');
    received = prompt;
    return { text: 'ok', model: 'test', duration_ms: 10, leftover: null };
  };
  await thread.send(consult);
  assert.equal(calls, 0);
  assert.equal(thread.draft, 'Check this');
  thread.review('pi', 'Pi', thread.draft, 'excerpt');
  const frozen = thread.reviewing!.prompt;
  thread.review('opencode', 'OpenCode', 'other', 'more');
  await Promise.all([thread.send(consult), thread.send(consult)]);
  assert.equal(received, frozen);
  assert.equal(calls, 1);
  assert.equal(thread.messages[1].text, 'ok');
  thread.vote('1', 'down');
  assert.equal(thread.messages[1].vote, 'down');
  thread.vote('1', null);
  assert.equal(thread.messages[1].vote, null);
  thread.review('pi', 'Pi', 'Why?', 'excerpt');
  assert.match(thread.reviewing!.prompt, /Previous answer: ok/);
  thread.cancel();
  thread.review('opencode', 'OpenCode', 'Why?', 'excerpt');
  assert.doesNotMatch(thread.reviewing!.prompt, /Previous answer/);
});

test('a provider failure releases the composer and cannot authorize a retry', async () => {
  const thread = new Questions();
  thread.review('pi', 'Pi', 'Check', 'input');
  await thread.send(async () => { throw { message: 'Unavailable' }; });
  assert.equal(thread.messages[1].error, 'Unavailable');
  assert.equal(thread.busy, false);
  assert.equal(thread.reviewing, null);
  await thread.send(async () => { throw new Error('must not run'); });
  assert.equal(thread.messages.length, 2);
});

test('a cleanup warning keeps the answer and is never part of the next prompt', async () => {
  const thread = new Questions();
  thread.review('opencode', 'OpenCode', 'Check', 'input');
  await thread.send(async () => ({ text: 'x'.repeat(3999) + '🟢', model: null, duration_ms: 20, leftover: 'cleanup command' }));
  assert.deepEqual(thread.cleanup, ['cleanup command']);
  assert.equal(thread.messages[1].error, undefined);
  thread.review('opencode', 'OpenCode', 'Next', 'input');
  assert.ok(thread.reviewing!.prompt.isWellFormed());
  assert.doesNotMatch(thread.reviewing!.prompt, /cleanup command/);
});
