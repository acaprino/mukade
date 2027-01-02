import { test } from 'node:test';
import assert from 'node:assert/strict';
import { adoptionRow, listing, applyPayload, cellState, confirmationLabel, displayedPlan, filterPlugins, mustReview, syncSummary, unlisted } from '../src/plugins/model.ts';
import { agentOf } from '../src/plugins/pages/project/write/jobs.ts';
import { plainPath, samePath } from '../src/plugins/format.ts';
import { addHarness, addInstalled, registryTransport } from '../src/plugins/registryWrite.ts';
import type { Plan, Plugin, Snapshot, Target } from '../src/plugins/types.ts';

const pi: Target = { id: 'pi', name: 'Pi', root: '/pi', harness: 'pi', executable: 'pi', enabled: true };
const codex: Target = { ...pi, id: 'codex', name: 'Codex', harness: 'codex', root: '/codex', executable: 'codex' };
const plugin: Plugin = {
  id: 'alpha',
  name: 'Alpha',
  source: 'company/store',
  store_plugin: 'formatter',
  policy: 'head',
  pinned_version: '',
  targets: [pi.id],
  distributions: [pi, codex].map(t => ({ harness: t.harness, path: '/release/' + t.id, version: '2' })),
};
const snapshot: Snapshot = {
  registry: { schema: 1, revision: 3, plugins: [plugin], targets: [pi, codex], settings: { auto_sync: false } },
  inventory: [
    {
      target_id: pi.id,
      complete: true,
      supported: true,
      error: null,
      plugins: [
        { id: 'copy', registry_id: plugin.id, managed: true, name: 'Alpha', path: '/copy', version: '1' },
        { id: 'existing', managed: false, name: 'Other', path: '/other', version: '1' },
      ],
    },
  ],
  activity: [],
  sync: { revision: 3, last_check: null, last_sync: null, pending: 1, blockers: 0, errors: 0, targets: {} },
};
const plan: Plan = {
  revision: 3,
  id: 'review',
  blockers: [],
  operations: [
    {
      target_id: pi.id,
      plugin_id: plugin.id,
      name: plugin.name,
      kind: 'update',
      from_version: '1',
      to_version: '2',
      reason: '',
      artifact: { digest: 'first' },
    },
  ],
};

test('Add a harness finds Pi during a pending sync, while registry writes still wait', async () => {
  const calls: string[] = [];
  let release!: () => void;
  const held = new Promise<void>(resolve => { release = resolve; });
  const request = registryTransport(async <T>(action: string) => {
    calls.push(action);
    if (action === 'sync_now') await held;
    return [pi] as T;
  });
  const syncing = request('sync_now');
  await Promise.resolve();
  const saving = request('save_target');
  const search = request('discover');
  assert.deepEqual(calls, ['sync_now', 'discover']);
  assert.deepEqual(await search, [pi]);
  release();
  await Promise.all([syncing, saving]);
  assert.deepEqual(calls, ['sync_now', 'discover', 'save_target']);
});

test('adding a harness after sync retries only a refused revision and never adds a duplicate', async () => {
  const target = { ...pi, id: 'pi2', root: '/pi2' };
  for (const change of ['revision', 'duplicate', 'timeout', 'still stale']) {
    const current = structuredClone(snapshot);
    current.registry.revision++;
    if (change === 'duplicate') current.registry.targets.push({ ...target, id: 'other', root: '/pi2/' });
    const revisions: unknown[] = [];
    const request = async <T>(action: string, payload: Record<string, unknown> = {}) => {
      if (action === 'snapshot') return current as T;
      assert.equal(action, 'save_target');
      assert.deepEqual(payload.target, target);
      revisions.push(payload.revision);
      if (change === 'timeout') throw new Error('reply lost');
      if (revisions.length === 1 || change === 'still stale') throw new Error('Registry revision changed; refresh before saving');
      return current as T;
    };
    const result = addHarness(request, snapshot, target, next => assert.equal(next, current));
    if (change === 'revision') assert.equal(await result, current);
    else await assert.rejects(result, change === 'timeout' ? /reply lost/ : change === 'duplicate' ? /already/ : /revision changed/);
    assert.deepEqual(revisions, change === 'revision' || change === 'still stale' ? [3, 4] : [3]);
  }
});

test('Pi review keeps known filters and starts legacy receipts with all resources excluded', () => {
  const old = { ...plan.operations[0], replaces_existing: true, pi_review: { filters: null } };
  const known = { ...old, target_id: 'second', pi_review: { filters: { autoload: false, extensions: [], prompts: ['keep.md'] } } };
  const review = { ...plan, operations: [old, known] };
  assert.equal(cellState(plugin, pi, snapshot, review).kind, 'restore');
  assert.deepEqual(syncSummary(snapshot, review).byKind, { restore: 2 });
  assert.equal(mustReview(review, review), true);
  assert.equal(applyPayload(review, 'skip').pi_restores, undefined);
  assert.deepEqual(applyPayload(review, 'confirm').pi_restores, [
    { target_id: pi.id, plugin_id: plugin.id, filters: { extensions: [], skills: [], prompts: [], themes: [] } },
    { target_id: 'second', plugin_id: plugin.id, filters: known.pi_review.filters },
  ]);
  const chosen = new Map([[old, { extensions: [] }]]);
  assert.deepEqual(applyPayload(review, 'confirm', chosen).pi_restores, [
    { target_id: pi.id, plugin_id: plugin.id, filters: { extensions: [] } },
    { target_id: 'second', plugin_id: plugin.id, filters: known.pi_review.filters },
  ]);
  const remote = { ...plan, operations: [{ ...plan.operations[0], pi_source: { source: 'npm:alpha@1.2.3', pin: '1.2.3', digest: 'first' } }] };
  assert.equal(mustReview(remote, remote), true);
});

test('Review counts a Pi restoration once alongside other operations', () => {
  const update = plan.operations[0];
  const restore = { ...update, kind: 'install', replaces_existing: true, pi_review: { filters: { autoload: false } } };
  const replace = { ...update, replaces_existing: true };
  const remove = { ...update, kind: 'remove' };
  assert.equal(confirmationLabel(plan), 'Apply 1 change');
  assert.equal(confirmationLabel({ ...plan, operations: [restore] }), 'Restore 1 Pi registration');
  assert.equal(confirmationLabel({ ...plan, operations: [update, restore] }), 'Apply 1 change and restore 1 Pi registration');
  assert.equal(confirmationLabel({ ...plan, operations: [replace, restore] }), 'Replace 1 installed copy and restore 1 Pi registration');
  assert.equal(confirmationLabel({ ...plan, operations: [remove, restore] }), 'Apply and uninstall 1 plugin and restore 1 Pi registration');
});

test('a sync overtaking an addition rechecks the proposal against the new revision once', async () => {
  const current = structuredClone(snapshot);
  current.registry.revision++;
  const sent: Record<string, unknown>[] = [];
  const refreshed: Snapshot[] = [];
  const request = async <T>(action: string, payload = {}): Promise<T> => {
    if (action === 'snapshot') return current as T;
    assert.equal(action, 'save_plugin');
    sent.push(payload);
    if (sent.length === 1) throw { message: 'Registry revision changed; refresh before saving' };
    return current as T;
  };
  await addInstalled(request, snapshot, plan, pi, snapshot.inventory[0].plugins[1], next => refreshed.push(next));
  assert.deepEqual(refreshed, [current]);
  assert.equal(sent.length, 2);
  assert.equal(sent[0].revision, 3);
  assert.deepEqual(sent[1], { ...sent[0], revision: 4 });
});

test('an addition cannot follow a changed profile, copy or proposed owner, or replay a lost reply', async () => {
  for (const change of ['profile', 'copy', 'managed', 'owner', 'timeout']) {
    const current = structuredClone(snapshot);
    current.registry.revision++;
    const installed = current.inventory[0].plugins[1];
    if (change === 'profile') current.registry.targets[0].root = '/moved';
    if (change === 'copy') installed.version = '2';
    if (change === 'managed') installed.managed = true;
    if (change === 'owner') current.registry.plugins[0].distributions[0].path = installed.path;
    const actions: string[] = [];
    const request = async <T>(action: string): Promise<T> => {
      actions.push(action);
      if (action === 'snapshot') return current as T;
      throw new Error(change === 'timeout' ? 'reply lost' : 'Registry revision changed; refresh before saving');
    };
    await assert.rejects(addInstalled(request, snapshot, plan, pi, snapshot.inventory[0].plugins[1], () => {}),
      change === 'timeout' ? /reply lost/ : /changed during sync/);
    assert.deepEqual(actions, change === 'timeout' ? ['save_plugin'] : ['save_plugin', 'snapshot']);
  }
});

test('one multi-harness entry only requests changes on selected harnesses', () => {
  assert.equal(cellState(plugin, pi, snapshot, plan).kind, 'update');
  assert.equal(cellState(plugin, codex, snapshot, plan).kind, 'none');
  assert.equal(cellState({ ...plugin, source_error: 'Missing source' }, pi, snapshot, plan).kind, 'source-error');
  assert.deepEqual(
    unlisted(snapshot, plan).map(item => item.plugin.name),
    ['Other'],
  );
  for (const search of ['ALPHA', 'company', 'formatter']) {
    assert.deepEqual(filterPlugins([plugin], search), [plugin]);
  }
  assert.deepEqual(filterPlugins([plugin], 'nonexistent'), []);
  assert.equal(agentOf(undefined), 'claude-code');
  assert.equal(agentOf({ auto_sync: false }), 'claude-code');
});

test('outdated plans are hidden and a change to reviewed files or ownership needs review', () => {
  assert.equal(displayedPlan(snapshot, { plan: { ...plan, revision: 2 }, observation: null }), null);
  assert.equal(mustReview(plan, plan), false);
  assert.equal(mustReview(plan, { ...plan, operations: [{ ...plan.operations[0], artifact: { digest: 'changed' } }] }), true);
  const replace = { ...plan, operations: [{ ...plan.operations[0], replaces_existing: true }] };
  assert.equal(mustReview(plan, replace), true);
  assert.deepEqual(applyPayload(replace, 'skip'), { plan_id: 'review', skip_replacements: true });
  assert.deepEqual(applyPayload(replace, 'confirm'), { plan_id: 'review', confirm_replacements: 1 });
});

test('both quick actions require review after a profile or revision changes', () => {
  const before = { ...plan, profiles: { pi } };
  const cell = cellState(plugin, pi, snapshot, before);
  assert.equal(mustReview(before, before, cell), false);
  for (const after of [
    { ...before, revision: before.revision + 1 },
    { ...before, profiles: { pi: { ...pi, root: '/elsewhere' } } },
    { ...before, profiles: { pi: { ...pi, harness: 'opencode' } } },
  ]) {
    assert.equal(mustReview(before, after), true);
    assert.equal(mustReview(before, after, cell), true);
  }
  assert.equal(mustReview(null, before, cell), true);
});

test('a deselected copy remains visible until its files are gone', () => {
  const off = { ...plugin, targets: [] };
  assert.deepEqual(cellState(off, pi, snapshot, null), { kind: 'none', from: '1' });
  assert.deepEqual(cellState(off, codex, snapshot, null), { kind: 'none' });
});
test('adoption on a second profile keeps one row and its original source and policy', () => {
  const installed = { ...snapshot.inventory[0].plugins[1], id: 'alpha@mukade-alpha' };
  const existing = adoptionRow(snapshot, codex, installed);
  const request = listing(installed, codex, 3, existing);
  assert.deepEqual(request.plugin, { ...plugin, targets: ['pi', 'codex'] });
  assert.deepEqual(request.adopt, { target_id: 'codex', native_id: installed.id, path: installed.path, version: installed.version });
  assert.equal(adoptionRow(snapshot, codex, { ...installed, id: 'different', name: plugin.name }), undefined);
});

test('an older copy turned off in the harness waits for no update once the plan leaves it alone', () => {
  const copy = { ...snapshot.inventory[0].plugins[0], enabled: false };
  const off = { ...snapshot, inventory: [{ ...snapshot.inventory[0], plugins: [copy] }] };
  assert.equal(cellState(plugin, pi, off, null).kind, 'update');
  assert.deepEqual(cellState(plugin, pi, off, { ...plan, operations: [] }), { kind: 'disabled', from: '1', to: '2' });
});

test('a copy that holds a plugin back is offered to its row, whatever its id', () => {
  const left = { ...snapshot.inventory[0].plugins[1], id: '/data/plugins/installed/a/b/plugin' };
  const held = { ...plan, operations: [], blocked: [{ target_id: pi.id, plugin_id: plugin.id, reason: 'Adopt it', native_id: left.id }] };
  assert.equal(adoptionRow(snapshot, pi, left), undefined);
  assert.equal(adoptionRow(snapshot, pi, left, held), plugin);
  assert.equal(adoptionRow(snapshot, codex, left, held), undefined);
  assert.equal(adoptionRow(snapshot, pi, left, { ...held, revision: 2 }), undefined);
});

test('a saved Windows profile is the one found again, and is shown without its prefix', () => {
  const saved = '\\\\?\\D:\\Profiles\\Box (1)\\home';
  assert.equal(plainPath(saved), 'D:\\Profiles\\Box (1)\\home');
  assert.equal(plainPath('\\\\?\\UNC\\server\\share'), '\\\\server\\share');
  assert.equal(plainPath('/home/me/.pi'), '/home/me/.pi');
  assert.ok(samePath(saved, 'd:/profiles/box (1)/home/'));
  assert.ok(!samePath(saved, 'D:\\Profiles\\Box (1)\\home-2'));
});

// On a line of its own: the shared import above changes with every other branch.
import { updateLabel } from '../src/plugins/model.ts';

test('an update that keeps the version never reads as a change of version', () => {
  assert.equal(updateLabel({ kind: 'update', from: '0.0.4', to: '0.0.5' }), 'Update 0.0.4 → 0.0.5');
  assert.equal(updateLabel({ kind: 'update', from: '0.0.5', to: '0.0.5' }), 'Reinstall 0.0.5');
  assert.equal(updateLabel({ kind: 'update', from: '0.0.5', to: '0.0.5', reason: 'Files missing' }), 'Restore 0.0.5');
});
