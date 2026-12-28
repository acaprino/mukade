import fs from 'node:fs';
import path from 'node:path';
import { root, write, mkdir } from './profiles.mjs';
import {
  id,
  kind,
  profile,
  bin,
  target,
  alpha,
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
  apply,
  inventory,
  installed,
  finish,
} from './plugin-lab.mjs';

const v1 = '1.0.0',
  v2 = '2.0.0',
  saved = path.join(profile, 'qa-preserve.txt');
const sibling = path.join(root, 'Secondo profilo 日本', ...(id === 'antigravity' ? ['.gemini', 'config'] : []));
mkdir(sibling);
write(saved, 'keep');
write(path.join(sibling, 'test.txt'), 'unchanged');
const control = digest(sibling);
function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  if (!step('target.save', () => edit('save_target', { target }))) return;
  step('target.overlap', () => edit('save_target', { target: { ...target, id: 'duplicate' } }, true));
  step('target.revision', () => call('save_target', { revision: 0, target }, true));
  if (!step('inventory.empty', () => assert(inventory().length === 0, 'Refusing a nonempty profile'))) return;
  step('target.disabled', () =>
    edit('save_target', { target: { ...target, id: 'second', root: sibling, enabled: false } }),
  );
  source(alpha, v1);
  step('source.inspect', () => {
    const r = call('inspect_plugin_source', { plugin: spec(alpha) });
    assert(JSON.stringify(r).includes(kind), 'Missing ' + kind + ' ' + JSON.stringify(Object.keys(r)));
  });
  if (!step('source.save', () => save(alpha))) return;
  step('target.in-use', () => edit('remove_target', { id: 'main' }, true));
  step('source.resolve', () => call('resolve', { id: alpha }));
  step('plan.invalid', () => call('apply', { plan_id: 'never-reviewed' }, true));
  let p;
  if (
    !step('install.preview', () => {
      const before = digest(profile);
      p = check();
      const ops = planOK(p, ['install']);
      assert(ops.length === 1, 'Expected install ' + JSON.stringify(p.blockers));
      assert(before === digest(profile), 'Profile changed during preview');
    })
  ) {
    if (!p?.operations?.length) return;
  }
  if (
    !step('install.apply', () => {
      apply(p, ['install']);
      installed(alpha, v1);
    })
  )
    return;
  step('install.repeat', () => {
    const before = digest(profile);
    assert(!planOK(check(), []).length && digest(profile) === before, 'Non-idempotent check');
  });
  step('install.replay', () => call('apply', { plan_id: p.id }, true));
  step('cleanup.keep', () => {
    edit('set_removal_policy', { mode: 'keep' });
    save(alpha, []);
    planOK(check(), []);
    assert(
      inventory().some((x) => x.version === v1),
      'Deselection removed plugin',
    );
    edit('select_plugin_target', { id: alpha, target_id: 'main' });
  });
  source(alpha, v2);
  if (
    !step('update.review', () => {
      p = check();
      assert(planOK(p, ['update']).length === 1, 'Expected update');
      installed(alpha, v1, inventory(call('list')));
    })
  )
    return;
  if (
    !step('update.apply', () => {
      apply(p, ['update']);
      installed(alpha, v2);
    })
  )
    return;
  step('update.repeat', () => planOK(check(), []));
  step('repair.forced', () => {
    const q = call('plan', { plugin_id: alpha, target_id: 'main', reinstall: alpha });
    apply(q, ['reinstall']);
    installed(alpha, v2);
  });
  step('repair.unavailable', () => {
    const offline = src(alpha) + '-offline';
    fs.renameSync(src(alpha), offline);
    try {
      const r = edit('check', {});
      assert(
        r.plan?.blockers?.length || r.errors?.length || JSON.stringify(r).includes('source_error'),
        'Missing source not flagged',
      );
      installed(alpha, v2);
    } finally {
      fs.renameSync(offline, src(alpha));
    }
  });
  step('maintenance.recover', () => {
    const r = call('recover_sync');
    assert(!r.errors?.length, 'Recovery error');
    planOK(check(), []);
  });
  step('cleanup.preview', () => {
    save(alpha, []);
    edit('set_removal_policy', { mode: 'remove' });
    const q = check();
    const ops = planOK(q, ['remove']);
    assert(ops.length === 1 && JSON.stringify(ops[0]).includes(alpha), 'Expected one QA removal');
    call('apply', { plan_id: q.id }, true);
    installed(alpha, v2);
  });
  step('cleanup.apply', () => {
    const q = check();
    const ops = planOK(q, ['remove']);
    assert(ops.length === 1 && JSON.stringify(ops[0]).includes(alpha), 'Unexpected removal');
    apply(q, ['remove'], { confirm_removals: 1 });
    assert(!inventory().length, 'Residue in inventory');
    edit('set_removal_policy', { mode: 'keep' });
  });
  step('registry.forget', () => {
    edit('remove_plugin', { id: alpha });
    edit('remove_target', { id: 'second' });
    edit('remove_target', { id: 'main' });
    const r = registry();
    assert(!r.plugins.length && !r.targets.length, 'Registry not empty');
  });
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  step('isolation.sentinels', () =>
    assert(
      fs.readFileSync(saved, 'utf8') === 'keep' &&
        fs.readFileSync(path.join(sibling, 'test.txt'), 'utf8') === 'unchanged',
      'Sentinel changed',
    ),
  );
  step('isolation.profile', () =>
    assert(control === digest(sibling), 'Disabled profile changed. Files: ' + fs.readdirSync(sibling).join(', ')),
  );
  finish();
}
