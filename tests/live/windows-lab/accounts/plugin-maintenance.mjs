// Extended playbook: real clients, synthetic packages, private Git origin, no model credentials.
import fs from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { zstdCompressSync } from 'node:zlib';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { spawnSync } from 'node:child_process';
import { root, work, env, lab, write, mkdir } from './profiles.mjs';
import {
  id,
  kind,
  profile,
  bin,
  target,
  alpha,
  beta,
  src,
  spec,
  source,
  local,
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
  tid = { target_id: 'main' };
const repo = path.join(root, 'origin'),
  sub = path.join(repo, 'entry');
const ref = pathToFileURL(repo).href + '#entry';
const git = (...args) => {
  const out = spawnSync('git', args, { cwd: repo, env, encoding: 'utf8', timeout: 30000, windowsHide: true });
  assert(out.status === 0, out.stderr);
  return out.stdout.trim();
};
function publish(v) {
  source(alpha, v, sub);
  git('add', 'entry');
  git('-c', 'commit.gpgsign=false', 'commit', '-qm', v);
  return git('rev-parse', 'HEAD');
}
const policy = (hash) =>
  save(alpha, ['main'], { source: ref, ...(hash ? { policy: 'pinned', pinned_version: hash } : {}) });
function checkVersion(v) {
  installed(alpha, v);
  assert(inventory().length === 1, 'Expected a single plugin');
}
function change(v) {
  const p = check();
  const ops = planOK(p, ['update', 'install', 'reinstall']);
  assert(ops.length === 1 && ops[0].to_version === v, 'Expected transition to ' + v);
  apply(p, ['install', 'update', 'reinstall']);
  checkVersion(v);
}
function native(args) {
  const p = spawnSync(target.executable, args, {
    cwd: work,
    env,
    encoding: 'utf8',
    windowsHide: true,
    timeout: 60000,
  });
  assert(!p.status && !p.error, p.error?.code || p.stderr);
  return p.stdout;
}
function toggle(entry) {
  const key = entry.id;
  if (id === 'claude_code') return (on) => native(['plugin', on ? 'enable' : 'disable', key, '--scope', 'user']);
  if (id === 'codex')
    return (on) => {
      const p = path.join(profile, 'config.toml'),
        s = fs.readFileSync(p, 'utf8');
      const group = s.split(/(?=^\[)/m).find((x) => x.startsWith('[plugins.') && x.split('\n')[0].includes(key));
      assert(group && /enabled\s*=\s*(true|false)/.test(group), 'Missing plugin switch');
      write(p, s.replace(group, group.replace(/enabled\s*=\s*(true|false)/, 'enabled = ' + on)));
    };
  if (id === 'deepseek_harness')
    return (on) => {
      const p = path.join(profile, 'profiles/tui/package.json'),
        m = JSON.parse(fs.readFileSync(p));
      const others = m.dsh.profile.bundles.filter((b) => b !== key);
      m.dsh.profile.bundles = on ? [...others, key] : others;
      write(p, m);
    };
  if (id === 'antigravity') return (on) => native(['plugin', on ? 'enable' : 'disable', entry.name]);
  if (id === 'hermes') return (on) => native(['plugins', on ? 'enable' : 'disable', entry.name]);
}
function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  if (id === 'codex')
    target.executable = path.join(
      lab,
      'codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe',
    );
  if (id === 'claude_code')
    target.executable = path.join(lab, 'claude_code/node_modules/@anthropic-ai/claude-code/bin/claude.exe');
  if (!step('target.native', () => edit('save_target', { target }))) return;
  if (!step('inventory.empty', () => assert(inventory().length === 0, 'Refusing a nonempty profile'))) return;
  step('target.rename', () => {
    edit('save_target', { target: { ...target, name: 'QA è 日本' } });
    assert(registry().targets[0].name === 'QA è 日本', 'Name not persisted');
  });
  step('target.disabled', () => {
    edit('save_target', { target: { ...target, enabled: false } });
    edit('check', tid, true);
    edit('save_target', { target });
  });
  step('mcp.status', () => {
    const r = call('mcp_status', tid);
    assert(r.supported === ['codex', 'claude_code'].includes(id) && !r.registered, 'Unexpected registration');
    if (!r.supported) {
      call('install_mcp', tid, true);
      call('remove_mcp', tid, true);
      return 'Unsupported registration refused';
    }
    try {
      assert(call('install_mcp', tid).current, 'MCP not current');
      assert(call('mcp_status', tid).registered, 'MCP missing');
      assert(call('install_mcp', tid).current, 'MCP reinstall failed');
    } finally {
      assert(!call('remove_mcp', tid).registered, 'MCP left behind');
    }
  });
  const store = path.join(root, 'store');
  for (const name of [alpha, beta]) source(name, v1, path.join(store, name));
  const catalog = (names) =>
    write(path.join(store, '.claude-plugin/marketplace.json'), {
      name: 'qa',
      plugins: names.map((name) => ({ name, source: './' + name, version: v1 })),
    });
  catalog([beta, alpha]);
  step('store.selection', () => {
    const preview = call('inspect_plugin_source', { plugin: { ...spec(alpha), source: store } });
    assert(preview.plugins?.join(',') === [alpha, beta].join(',') && !registry().plugins.length, 'Bad catalog');
    save(alpha, [], { source: store, store_plugin: alpha });
    for (const names of [
      [alpha, beta],
      [beta, alpha],
    ]) {
      catalog(names);
      const found = call('resolve', { id: alpha }).registry.plugins[0];
      assert(
        found.store_plugin === alpha &&
          found.distributions.some((x) => x.harness === kind && x.name === alpha) &&
          !found.distributions.some((x) => x.name === beta),
        'Wrong catalog entry',
      );
    }
    catalog([beta]);
    call('resolve', { id: alpha }, true);
    assert(!inventory().length, 'Catalog changed profile');
  });
  if (registry().plugins.length) edit('remove_plugin', { id: alpha });
  step('invalid.source', () => {
    const bad = path.join(root, 'bad');
    write(path.join(bad, 'package.json'), '{bad');
    call('inspect_plugin_source', { plugin: { ...spec(alpha), source: bad } }, true);
    call('inspect_plugin_source', { plugin: { ...spec(alpha), source: ref.split('#')[0] + '#../outside' } }, true);
    assert(!inventory().length, 'Invalid source changed profile');
  });
  if (id === 'opencode')
    step('jsonc.protect', () => {
      const p = path.join(profile, 'opencode.jsonc');
      write(p, '{ /* QA */ }');
      try {
        const row = call('scan').inventory.find((x) => x.target_id === 'main');
        assert(
          !row.complete && row.error.includes('jsonc') && fs.readFileSync(p, 'utf8') === '{ /* QA */ }',
          'JSONC not protected',
        );
      } finally {
        fs.unlinkSync(p);
      }
    });
  mkdir(repo);
  git('init', '-q');
  const first = publish(v1);
  if (
    !step('git.subdirectory', () => {
      policy(first);
      change(v1);
    })
  )
    return;
  step('pin.freeze', () => {
    publish(v2);
    planOK(check(), []);
    checkVersion(v1);
  });
  if (
    !step('pin.follow', () => {
      policy();
      change(v2);
    })
  )
    return;
  step('pin.rollback', () => {
    policy(first);
    change(v1);
  });
  step('pin.return', () => {
    policy();
    change(v2);
  });
  step('scoped.reinstall', () => {
    const p = call('plan', { ...tid, plugin_id: alpha, reinstall: alpha });
    apply(p, ['reinstall']);
    checkVersion(v2);
  });
  const entry = installed(alpha, v2);
  const switcher = toggle(entry);
  if (switcher)
    step('native.toggle', () => {
      try {
        switcher(false);
        assert(installed(alpha, v2).enabled === false, 'Disabled state missing');
      } finally {
        switcher(true);
      }
      assert(installed(alpha, v2).enabled === true, 'Enabled state missing');
    });
  else verdict('native.toggle', 'N/A', 'No native enabled flag');
  step('custom.instructions', () => {
    const info = call('custom_instructions', { id: alpha, create: true });
    assert(info && typeof info === 'object' && Object.keys(info).length, 'No instructions info');
    assert(!!call('custom_instructions', { id: alpha }), 'Cannot read back');
  });
  step('repair.edited', () => {
    const p = path.join(entry.path, 'stamp.txt');
    assert(local(p) && fs.readFileSync(p, 'utf8') === v2, 'Wrong file');
    write(p, 'modified');
    const plan = check(),
      ops = planOK(plan, ['update', 'reinstall']);
    assert(ops.length === 1, 'No drift detected');
    apply(plan, ['update', 'reinstall']);
    checkVersion(v2);
  });
  step('registry.adopt', () => {
    const before = installed(alpha, v2);
    edit('remove_plugin', { id: alpha });
    const unmanaged = inventory();
    assert(unmanaged.length === 1 && !unmanaged[0].managed, 'Removal of a row destroyed or retained ownership');
    edit('save_plugin', { plugin: { ...spec(alpha), source: ref }, adopt: { ...tid, native_id: before.id } });
    call('resolve', { id: alpha });
    assert(inventory().filter((x) => x.managed).length === 1, 'Missing adoption');
  });
  const session = {
    claude_code: path.join(profile, 'projects', 'qa', 'qa.jsonl'),
    codex: path.join(profile, 'sessions', '2026', '01', '02', 'rollout-qa.jsonl'),
    pi: path.join(profile, 'sessions', '--qa--', 'qa.jsonl'),
    opencode: env.OPENCODE_DB,
    antigravity: path.join(env.MUKADE_AGY_HOME, 'conversations', 'qa.pb'),
    hermes: path.join(profile, 'state.db'),
    deepseek_harness: path.join(profile, 'sessions', 'qa', 'session.v4.jsonl.zstd'),
  }[id];
  const mockSession = () => {
    mkdir(path.dirname(session));
    if (session.endsWith('.db')) {
      const db = new DatabaseSync(session);
      try {
        db.exec('CREATE TABLE IF NOT EXISTS qa_activity (n INTEGER); INSERT INTO qa_activity VALUES (1)');
      } finally {
        db.close();
      }
    } else if (session.endsWith('.zstd')) fs.appendFileSync(session, zstdCompressSync('{}\n'));
    else fs.appendFileSync(session, '{}\n');
  };
  const watch = () => call('watch_status');
  step('watch.consent', () => {
    edit('settings', { auto_sync: false, watch_local: false });
    assert(watch() === null, 'Monitor is active');
    edit('settings', { auto_sync: true, watch_local: true });
    const local_before = watch();
    assert(!!local_before, 'No fingerprint');
    edit('settings', { auto_sync: false, watch_local: false });
    const r = call('sync_now', { automatic: true, local_before });
    assert(!r.applied && !r.watch_ack, 'Sync without consent');
  });
  edit('settings', { auto_sync: true, watch_local: true });
  for (const stage of ['create', 'append'])
    step('watch.' + stage, () => {
      const before = watch();
      mockSession();
      assert(JSON.stringify(watch()) === JSON.stringify(before), 'Session storage changed plugin fingerprint');
    });
  if (['pi', 'opencode'].includes(id))
    step('watch.restore', () => {
      const config = path.join(profile, id === 'pi' ? 'settings.json' : 'opencode.json');
      const row = JSON.parse(fs.readFileSync(config)),
        k = id === 'pi' ? 'packages' : 'plugins';
      assert(row[k]?.length === 1, 'Expected one package');
      const before = watch(),
        start = performance.now();
      write(config, { ...row, [k]: [] });
      assert(JSON.stringify(before) !== JSON.stringify(watch()), 'Change ignored');
      const r = call('sync_now', { automatic: true, local_before: before });
      assert(r.watch_ack && r.applied === 1 && !r.watch_retry && !r.errors?.length, 'Repair not acknowledged');
      checkVersion(v2);
      assert(performance.now() - start < 60000, 'Over one minute');
    });
  step('sync.automatic', () => {
    edit('settings', { auto_sync: true, watch_local: true });
    const r = call('sync_now', { automatic: true });
    assert(!r.errors?.length, JSON.stringify(r.errors));
    checkVersion(v2);
  });
  step('bulk.pair', () => {
    source(beta, v1);
    save(beta);
    publish('2.1.0');
    const p = check();
    const ops = planOK(p, ['install', 'update', 'reinstall']);
    assert(new Set(ops.map((o) => o.plugin_id)).size === 2, 'Expected two distinct operations');
    apply(p, ['install', 'update', 'reinstall']);
    const found = inventory();
    installed(alpha, '2.1.0', found);
    installed(beta, v1, found);
    assert(found.length === 2, 'Unexpected copies');
  });
  step('cleanup.skip', () => {
    save(beta, []);
    edit('set_removal_policy', { mode: 'remove' });
    const p = check();
    const ops = planOK(p, ['remove']);
    assert(ops.length === 1 && JSON.stringify(ops[0]).includes(beta), 'Incorrect cleanup preview');
    call('apply', { plan_id: p.id, skip_removals: true });
    assert(inventory().length === 2, 'Removed despite skip');
  });
  step('cleanup.immediate', () => {
    edit('set_removal_policy', { mode: 'immediate' });
    const ops = planOK(check(), ['remove']);
    assert(ops.length === 1 && JSON.stringify(ops[0]).includes(beta), 'Unexpected immediate plan');
    call('sync_now', { automatic: true });
    checkVersion('2.1.0');
  });
  step('cleanup.reset', () => {
    edit('set_removal_policy', { mode: 'keep' });
    edit('settings', { auto_sync: false, watch_local: false });
  });
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  finish();
}
