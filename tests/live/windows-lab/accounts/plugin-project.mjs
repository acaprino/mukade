// Build the repository's own .mp fixture using the portable runtime.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { appDir, root, work, env, lab, mkdir, write } from './profiles.mjs';
import {
  id,
  kind,
  bin,
  target,
  alpha,
  verdict,
  assert,
  step,
  call,
  edit,
  save,
  check,
  planOK,
  apply,
  inventory,
  local,
  finish,
} from './plugin-lab.mjs';

const pack = path.join(lab, 'src/crates/plugin-factory/tests/common/make_project.py');
const python = path.join(appDir, 'resources/python/python.exe');
const files = path.join(root, 'projects'),
  file = path.join(files, 'first.mp'),
  out = path.join(root, 'exports');
const extract = (h, folder = out) => ({ id: alpha, harness: h, folder });
function run() {
  if (!bin || !fs.existsSync(python) || !fs.existsSync(pack)) {
    verdict('archive.pack', 'BLOCKED', 'Need setup.ps1 sources, CLI and embedded Python');
    return;
  }
  if (
    !step('archive.pack', () => {
      mkdir(files);
      for (const name of ['first', 'second']) {
        const b = spawnSync(python, [pack, path.join(lab, 'src/factory'), files, name], {
          cwd: work,
          env,
          encoding: 'utf8',
          timeout: 60000,
          windowsHide: true,
        });
        assert(b.status === 0, b.stderr?.slice(-460) || 'Pack failed');
      }
    })
  )
    return;
  if (
    !step('archive.resolve', () => {
      edit('save_target', { target });
      assert(!inventory().length, 'Refusing a nonempty profile');
      save(alpha, ['main'], { source: file });
      const archive = call('resolve', { id: alpha }).registry.plugins[0].resolved_project;
      assert(archive?.digest && archive.harnesses.includes(kind), 'Missing adapter');
    })
  )
    return;
  step('archive.unsupported', () => {
    call('extract_plugin', extract('pi'), true);
    call('extract_plugin', { ...extract(kind), digest: 'wrong' }, true);
    assert(!fs.existsSync(out), 'Unexpected export');
  });
  step('archive.stale', () => {
    const p = check();
    assert(planOK(p, ['install']).length === 1, 'Expected install');
    fs.copyFileSync(path.join(files, 'second.mp'), file);
    call('extract_plugin', extract(kind), true);
    call('apply', { plan_id: p.id }, true);
    assert(!fs.existsSync(out) && !inventory().length, 'Stale archive applied');
  });
  const p = check();
  planOK(p, ['install']);
  step('archive.export', () => {
    call('extract_plugin', extract(kind));
    const names = fs.readdirSync(out, { recursive: true }).map((p) => p.split(path.sep).join('/'));
    const manifests = {
      codex: '.codex-plugin/plugin.json',
      claude_code: '.claude-plugin/plugin.json',
      opencode: 'package.json',
    };
    for (const [h, m] of Object.entries(manifests))
      assert(names.some((x) => x.endsWith(m)) === (id === h), 'Wrong exported files ' + names.join(','));
  });
  if (
    !step('archive.install', () => {
      apply(p, ['install']);
      const found = inventory();
      assert(
        found.length === 1 && found[0].managed && found[0].version === '0.1.0' && local(found[0].path),
        'Unverified installation',
      );
      planOK(check(), []);
    })
  )
    return;
  step('archive.damaged', () => {
    const original = fs.readFileSync(file);
    try {
      write(file, 'not an archive');
      const r = edit('check', {});
      assert(
        (r.errors?.length || r.plan?.blockers?.length || r.registry?.plugins[0]?.source_error) &&
          !r.plan?.operations?.length,
        'Damage not reported',
      );
      assert(inventory().length === 1, 'Working copy disappeared');
      call('extract_plugin', extract(kind, path.join(root, 'invalid')), true);
    } finally {
      fs.writeFileSync(file, original);
    }
  });
  step('archive.recover', () => planOK(check(), []));
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  finish();
}
