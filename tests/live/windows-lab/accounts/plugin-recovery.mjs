// Recreate a stop between two independent target writes. No termination of user processes.
import fs from 'node:fs';
import path from 'node:path';
import { root, env, mkdir, write } from './profiles.mjs';
import {
  id,
  bin,
  target,
  alpha,
  source,
  local,
  assert,
  step,
  verdict,
  edit,
  save,
  call,
  check,
  finish,
} from './plugin-lab.mjs';

const companion = path.join(root, 'alternate', ...(id === 'antigravity' ? ['.gemini', 'config'] : []));
const second = { ...target, id: 'second', root: companion, name: 'Second' };
const journal = path.join(env.MUKADE_DATA_DIR, 'plugins', 'journal.json');
function verify(left, right) {
  const rows = call('scan').inventory;
  for (const [key, v] of [
    ['main', left],
    ['second', right],
  ]) {
    const row = rows.find((x) => x.target_id === key);
    assert(row?.complete && row.plugins.length === (v ? 1 : 0), 'Unexpected inventory for ' + key);
    if (!v) continue;
    const entry = row.plugins[0];
    assert(
      entry.managed &&
        entry.version === v &&
        local(entry.path) &&
        fs.readFileSync(path.join(entry.path, 'stamp.txt'), 'utf8') === v,
      'Wrong version for ' + key,
    );
  }
}
function commit(ops, expected, verb) {
  assert(!ops.blockers?.length && ops.operations?.length === expected.length, 'Wrong plan size');
  for (const target_id of expected)
    assert(
      ops.operations.some((o) => o.target_id === target_id && o.kind === verb && o.plugin_id === alpha),
      'Unexpected operation for ' + target_id,
    );
  const r = call('apply', { plan_id: ops.id });
  assert(!r.errors?.length, 'Apply errors');
}
function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  mkdir(companion);
  if (
    !step('pair.create', () => {
      edit('save_target', { target });
      edit('save_target', { target: second });
      verify(null, null);
    })
  )
    return;
  const v1 = '1.0.0',
    v2 = '2.0.0',
    v3 = '3.0.0';
  if (
    !step('pair.install', () => {
      source(alpha, v1);
      save(alpha, ['main', 'second']);
      commit(check(), ['main', 'second'], 'install');
      verify(v1, v1);
    })
  )
    return;
  if (
    !step('pair.scoped', () => {
      source(alpha, v2);
      commit(check({ target_id: 'main' }), ['main'], 'update');
      verify(v2, v1);
    })
  )
    return;
  if (
    !step('journal.interrupted', () => {
      const record = JSON.parse(fs.readFileSync(journal));
      assert(record.completed?.length === 1 && record.completed[0].target_id === 'main', 'No completed operation');
      write(journal, { ...record, status: 'running' });
      const r = call('recover_sync');
      assert(
        !r.errors?.length && JSON.parse(fs.readFileSync(journal)).status === 'interrupted',
        'Missing interruption notice',
      );
      verify(v2, v1);
    })
  )
    return;
  if (
    !step('journal.resume', () => {
      commit(check(), ['second'], 'update');
      verify(v2, v2);
      assert(!check().operations.length, 'Unexpected second repair');
    })
  )
    return;
  step('pair.disabled', () => {
    edit('save_target', { target: { ...second, enabled: false } });
    source(alpha, v3);
    commit(check(), ['main'], 'update');
    edit('save_target', { target: second });
    verify(v3, v2);
  });
  step('pair.restore', () => {
    commit(check(), ['second'], 'update');
    verify(v3, v3);
  });
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  finish();
}
