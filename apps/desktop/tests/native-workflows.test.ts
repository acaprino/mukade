import { test } from 'node:test';
import assert from 'node:assert/strict';
import { authoringPrompt, proposedRoutes, availableSuggestions, choices, filterWorkflows, moveEarlier, workflowRows, type Preview } from '../src/plugins/pages/sync/workflows.ts';

test('the list keeps saved order, distinguishes namesakes and uses resolved goal IDs for status', () => {
  const skill = { name: 'review', plugin: 'design', description: 'Review', explicit_only: false };
  const goal = { goal: 'Check the cart', command: '', exclude: '', steps: ['design/skills/review'] };
  const intents = [
    { ...goal, id: 'changed', steps: ['deploy'] },
    { ...goal, id: 'ready', command: 'buy', exclude: 'Only explain a receipt', steps: ['store/skills/review', 'design/skills/review'] },
    { ...goal, id: 'missing', goal: 'Ship', steps: ['design/skills/review', 'store/skills/release'] },
    { ...goal, id: 'manual', steps: ['manual'] },
  ];
  const rows = workflowRows({
    target_id: 'work', revision: 1, delivery: 'managed', authoring: '', review: '', suggestions: [], changed_steps: {},
    catalog: { hooks: {}, skills: {
      'design/skills/review': skill, 'store/skills/review': { ...skill, plugin: 'store' },
      deploy: { ...skill, name: 'deploy' }, manual: { ...skill, name: 'manual', explicit_only: true },
    } },
    routes: { policies: [], intents },
    active: { intents: [intents[1]], policies: [], warnings: [], covered_policies: {}, prompt: '' },
  });
  assert.deepEqual(rows.map(row => row.goal.id), ['changed', 'ready', 'missing', 'manual']);
  assert.deepEqual(rows[1].steps, ['review (store)', 'review (design)']);
  assert.deepEqual(rows[2].steps, ['review (design)', 'release']);
  assert.match(rows[0].reason, /changed/);
  assert.equal(rows[1].reason, '');
  assert.match(rows[2].reason, /store\/skills\/release is missing or disabled/);
  assert.match(rows[3].reason, /manual invocation/);
  assert.deepEqual(filterWorkflows(rows, ' cart ', 'active'), [rows[1]]);
  assert.deepEqual(filterWorkflows(rows, 'review', 'paused'), [rows[2]]);
  assert.deepEqual(filterWorkflows(rows, 'BUY', 'all'), [rows[1]]);
  assert.deepEqual(filterWorkflows(rows, 'Receipt', 'all'), [rows[1]]);
  assert.deepEqual(filterWorkflows(rows, 'release', 'active'), []);
});

test('session rules, manual commands and steps in existing workflows stay out of automatic suggestions', () => {
  const skill = { name: 'review', plugin: 'design', description: 'Review', explicit_only: false };
  const draft = { policies: ['voice'], intents: [{ id: 'one', goal: 'Review', command: '', exclude: '', steps: ['review'] }] };
  const preview: Preview = {
    target_id: 'a', authoring: 'Propose goals.', changed_steps: {}, revision: 1, delivery: 'managed', active: { ...draft, warnings: [], prompt: '', covered_policies: {} }, review: 'abc',
    catalog: { hooks: {}, skills: { review: skill, voice: skill, flow: skill, manual: { ...skill, explicit_only: true } } },
    routes: draft,
    suggestions: ['review', 'voice', 'flow'].map(key => ({ ...draft.intents[0], id: key, steps: [key] })),
  };
  const prompt = authoringPrompt({ ...preview, active: { ...preview.active, prompt: 'private instructions', covered_policies: { voice: 'private body' } } }, draft, 'Migliora il pagamento');
  assert.match(prompt, /Migliora il pagamento/);
  assert.match(prompt, /"key":"flow"/);
  assert.doesNotMatch(prompt, /manual|private|"key":"voice"/);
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

test('AI additions preserve the draft and refuse invalid envelopes before registry review', () => {
  const draft = { policies: ['voice'], intents: [] };
  const proposal = { policies: [], intents: [{ id: 'buy', goal: 'Checkout', steps: ['review', 'flow'] }] };
  const response = '```json\n' + JSON.stringify(proposal) + '\n```';
  assert.deepEqual(proposedRoutes(response, draft), { policies: ['voice'], intents: proposal.intents });
  for (const bad of ['Some text', 'null', '{}', '{"policies":[],"intents":[]}', JSON.stringify({ ...proposal, confirm: 'yes' })]) {
    assert.throws(() => proposedRoutes(bad, draft));
  }
  assert.deepEqual(draft, { policies: ['voice'], intents: [] });
});
