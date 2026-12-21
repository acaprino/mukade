import { test } from 'node:test';
import assert from 'node:assert/strict';
import { availableSuggestions, choices, moveEarlier, type Preview } from '../src/plugins/pages/sync/workflows.ts';

test('session rules, manual commands and steps in existing workflows stay out of automatic suggestions', () => {
  const skill = { name: 'review', plugin: 'design', description: 'Review', explicit_only: false };
  const draft = { policies: ['voice'], intents: [{ id: 'one', goal: 'Review', command: '', exclude: '', steps: ['review'] }] };
  const preview: Preview = {
    target_id: 'a', revision: 1, delivery: 'managed', active: { warnings: [], prompt: '' }, review: 'abc',
    catalog: { hooks: {}, skills: { review: skill, voice: skill, flow: skill, manual: { ...skill, explicit_only: true } } },
    routes: draft,
    suggestions: ['review', 'voice', 'flow'].map(key => ({ ...draft.intents[0], id: key, steps: [key] })),
  };
  assert.deepEqual(availableSuggestions(draft, preview.suggestions).map(i => i.id), ['flow']);
  assert.deepEqual(choices(preview, draft).map(i => i.value), ['flow']);
  assert.deepEqual(choices(preview, draft, draft.intents[0]).map(i => i.value), ['flow']);
  assert.deepEqual(choices(preview, draft, { steps: [] }).map(i => i.value), ['review', 'flow']);
});

test('moving an ordered step leaves the reviewed version intact', () => {
  const saved = ['a', 'b', 'c'];
  assert.deepEqual(moveEarlier(saved, 'c'), ['a', 'c', 'b']);
  assert.deepEqual(moveEarlier(saved, 'a'), ['a', 'b', 'c']);
  assert.deepEqual(saved, ['a', 'b', 'c']);
});
