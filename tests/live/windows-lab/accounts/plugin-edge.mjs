// Safeguards, migration and maintenance with one disposable profile per adapter.
import fs from 'node:fs';
import path from 'node:path';
import { root, env, write } from './profiles.mjs';
import {
  id,
  kind,
  bin,
  target,
  alpha,
  beta,
  src,
  spec,
  source,
  digest,
  verdict,
  assert,
  step,
  call,
  registry,
  edit,
  save,
  check,
  planOK,
  inventory,
  installed,
  finish,
} from './plugin-lab.mjs';

const tid = { target_id: 'main' },
  v = '1.0.0';
function migrate() {
  const dir = path.join(root, 'legacy'),
    notes = path.join(dir, 'custom-instructions', alpha, 'notes', 'rule.md');
  write(notes, 'initial');
  write(path.join(dir, 'registry.json'), {
    schema: 1,
    revision: 44,
    settings: { auto_sync: true, python: 'old' },
    projects: [],
    targets: [{ ...target, exclusive: true, executable: 'old' }],
    plugins: [spec(alpha)],
  });
  const payload = { directory: dir, include_ai: false };
  const preview = () => call('import_muro', payload);
  const first = preview();
  assert(!first.imported && first.review, 'No review');
  write(notes, 'updated');
  const before = digest(dir);
  const commit = (review, refuse) => call('import_registry', { ...payload, revision: 0, confirm: review }, refuse);
  commit(first.review, true);
  assert(commit(preview().review).imported, 'Import failed');
  const r = registry();
  assert(
    r.revision === 1 &&
      !r.settings.auto_sync &&
      !r.settings.python &&
      !r.targets[0].enabled &&
      !r.targets[0].executable &&
      !r.targets[0].exclusive,
    'Unsafe import',
  );
  const copy = path.join(env.MUKADE_DATA_DIR, 'plugins', 'custom-instructions', alpha, 'notes', 'rule.md');
  assert(fs.readFileSync(copy, 'utf8') === 'updated' && before === digest(dir), 'Wrong notes or source modified');
  call('import_registry', payload, true);
}
function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  source(alpha, v);
  const normal = env.MUKADE_DATA_DIR;
  env.MUKADE_DATA_DIR = path.join(root, 'imported');
  try {
    step('import.review', migrate);
  } finally {
    env.MUKADE_DATA_DIR = normal;
  }
  step('discover.profile', () => {
    const all = call('discover');
    assert(Array.isArray(all), 'Expected list');
    const found = all.filter((x) => x.harness === kind);
    assert(
      found.some((x) => x.executable && x.config_root),
      'No executable and profile proposed in isolated PATH',
    );
  });
  step('registry.read', () => {
    const l = call('list'),
      s = call('snapshot');
    assert(
      !l.jobs.length &&
        !s.jobs.length &&
        JSON.stringify(l.registry) === JSON.stringify(s.registry) &&
        call('status'),
      'Inconsistent initial read',
    );
  });
  step('jobs.refuse', () => {
    assert(call('jobs').length === 0, 'Unexpected jobs');
    call('cancel_job', { id: 'qa-missing' }, true);
    call('adapt', { id: 'qa-missing', harness: kind }, true);
    call('open_custom_instructions', { id: 'qa-missing' }, true);
    assert(call('jobs').length === 0, 'Unexpected job');
  });
  step('settings.refuse', () => {
    const before = registry().revision;
    edit('settings', { settings: { python: 'invalid' } }, true);
    edit('settings', { auto_sync: true, watch_local: 'yes' }, true);
    edit('set_removal_policy', { mode: 'invalid' }, true);
    call('create_project', {}, true);
    assert(registry().revision === before, 'Invalid operation committed');
  });
  step('target.unsupported', () => {
    for (const harness of ['vscode_copilot', 'antigravity_ide'])
      edit('save_target', { target: { ...target, harness } }, true);
    assert(!registry().targets.length, 'IDE unexpectedly writable');
  });
  if (!step('target.save', () => edit('save_target', { target }))) return;
  if (!step('inventory.empty', () => assert(!inventory().length, 'Non-empty profile'))) return;
  step('source.incompatible', () => {
    const folder = src(beta);
    write(path.join(folder, kind === 'codex' ? '.claude-plugin/plugin.json' : '.codex-plugin/plugin.json'), {
      name: beta,
      version: v,
      description: 'Test',
    });
    try {
      save(beta);
      const q = edit('check', {});
      assert(
        !q.plan?.operations?.length &&
          !!(q.plan?.blockers?.length || q.errors?.length || q.registry?.plugins?.[0]?.source_error),
        'No incompatibility reported',
      );
      assert(!inventory().length, 'Unexpected installation');
    } finally {
      if (registry().plugins.some((x) => x.id === beta)) edit('remove_plugin', { id: beta });
    }
  });
  if (!step('source.save', () => save(alpha))) return;
  step('plan.stale', () => {
    const p = check();
    assert(planOK(p, ['install']).length === 1, 'Missing install');
    edit('save_target', { target: { ...target, name: 'Renamed' } });
    call('apply', { plan_id: p.id }, true);
    assert(!inventory().length, 'Stale plan applied');
  });
  step('settings.background', () => {
    edit('settings', { auto_sync: true, background_sync: false, auto_install_update: false, auto_restore: false });
    for (const extra of [{ background: true }, {}]) {
      const r = call('sync_now', { automatic: true, ...extra });
      assert(!r.applied && !inventory().length, 'Unexpected change');
    }
  });
  step('export.nonproject', () => call('extract_plugin', { id: alpha }, true));
  if (
    !step('sync.manual', () => {
      edit('settings', { auto_sync: false, auto_install_update: true, auto_restore: true });
      const p = check();
      assert(planOK(p, ['install']).length === 1, 'Missing install');
      const r = call('sync_now');
      assert(!r.errors?.length, 'Sync error');
      installed(alpha, v);
    })
  )
    return;
  step('routes.preview', () => {
    const r = call('orchestration', { ...tid, suggest: true });
    const data = { ...tid, revision: r.revision, routes: r.routes };
    call('save_orchestration', { ...data, confirm: 'stale' }, true);
    call('save_orchestration', { ...data, confirm: r.review });
    assert(!!call('orchestration', tid).routes, 'Routes missing');
  });
  step('routes.hooks', () => {
    const start = call('session_start', tid),
      after = call('post_tool_use', tid);
    assert(
      start.hookSpecificOutput?.hookEventName === 'SessionStart' &&
        after.hookSpecificOutput?.hookEventName === 'PostToolUse',
      'Wrong hook',
    );
    assert(call('dispatch', { ...tid, task: 'Check QA version' }).status, 'Missing dispatch status');
  });
  step('cleanup.protect', () => {
    edit('remove_plugin', { id: alpha });
    edit('set_removal_policy', { mode: 'keep' });
    const before = inventory();
    assert(before.length === 1 && !before[0].managed, 'Unmanaged copy missing');
    const ops = planOK(check(), id === 'codex' ? ['update'] : []);
    assert(
      ops.every((o) => o.codex_agents_cleanup === true && !o.plugin_id),
      'Unexpected update on unmanaged copy',
    );
    const r = call('sync_now');
    assert(!r.errors?.length, 'Sync error');
    assert(
      inventory().some((x) => !x.managed && x.version === v),
      'Unmanaged copy lost',
    );
  });
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  finish();
}
