// Run each harness in a NEW lab directory. Only generated test plugins are allowed.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { ids, lab, env, root, home, work, exe, harnesses, mkdir, write, options } from './profiles.mjs';

export const adapters = {
  codex: 'codex',
  claude_code: 'claude-code',
  pi: 'pi',
  opencode: 'opencode',
  hermes: 'hermes',
  deepseek_harness: 'deepseek',
  antigravity: 'antigravity',
};
export const id = ids[0],
  kind = adapters[id];
if (ids.length !== 1 || !kind || !options.run.startsWith('pl-'))
  throw Error('Use --run pl-<unique> --only <one plugin harness>');
if (process.platform !== 'win32') throw Error('Use the dedicated Windows test VM');
if (
  fs.readdirSync(env.MUKADE_DATA_DIR).length ||
  fs.existsSync(path.join(root, '.plugin-test')) ||
  fs.existsSync(path.join(root, '.mode'))
)
  throw Error('Use an unused --run');
fs.writeFileSync(path.join(root, '.plugin-test'), id, { flag: 'wx' });
export const profile =
  id === 'opencode'
    ? path.join(env.XDG_CONFIG_HOME, 'opencode')
    : id === 'antigravity'
      ? path.join(home, '.gemini', 'config')
      : env[harnesses[id][1]];
mkdir(profile);
if (fs.readdirSync(profile).length) throw Error('Profile is not empty');
export const bin = env[harnesses[id][3]];
const pathKey = Object.keys(env).find((k) => k.toLowerCase() === 'path');
env[pathKey] = [
  path.join(lab, 'tools/node_modules/.bin'),
  ...Object.keys(adapters)
    .map((k) => env[harnesses[k][3]])
    .filter(Boolean)
    .map((f) => path.dirname(f)),
  env[pathKey],
].join(path.delimiter);
Object.assign(env, {
  DISABLE_UPDATES: '1',
  AGY_CLI_DISABLE_AUTO_UPDATE: '1',
  DSH_AGENTS_HOME: path.join(home, 'agents'),
  GIT_CONFIG_NOSYSTEM: '1',
  GIT_CONFIG_GLOBAL: 'NUL',
  npm_config_cache: path.join(root, 'npm'),
  npm_config_audit: 'false',
  UV_CACHE_DIR: path.join(lab, 'uv-cache'),
  UV_PYTHON_INSTALL_DIR: path.join(lab, 'python'),
  UV_NO_PROGRESS: '1',
  UV_LINK_MODE: 'copy',
  PYTHONDONTWRITEBYTECODE: '1',
  GIT_AUTHOR_NAME: 'Mukade QA',
  GIT_COMMITTER_NAME: 'Mukade QA',
  GIT_AUTHOR_EMAIL: 'qa@localhost',
  GIT_COMMITTER_EMAIL: 'qa@localhost',
});
export const target = {
  id: 'main',
  harness: kind,
  name: 'QA ' + kind,
  root: profile,
  enabled: true,
  executable: bin || '',
};
export const alpha = 'qa-alfa',
  beta = 'qa-beta';
export const src = (name) => path.join(root, 'Sorgenti è', name);
export const spec = (name, targets = ['main']) => ({
  id: name,
  name,
  source: src(name),
  policy: 'head',
  pinned_version: '',
  targets,
  distributions: [],
});
export function source(name, v, folder = src(name)) {
  const data = { name, version: v, description: 'QA ' + name + ' v' + v };
  const put = (p, body) => write(path.join(folder, p), body);
  put(
    'skills/' + name + '/SKILL.md',
    '---\nname: ' + name + '\ndescription: Check ' + name + ' version ' + v + '\n---\nQA-' + name + '-' + v + '\n',
  );
  put('stamp.txt', v);
  put('package.json', {
    ...data,
    type: 'module',
    main: './index.js',
    pi: { skills: ['./skills'] },
    opencode: {},
    dsh: { bundle: { patch: './layer.yml' } },
  });
  put('layer.yml', '[]\n');
  put(
    'index.js',
    'import {fileURLToPath} from "node:url";import {readFileSync} from "node:fs";const file=fileURLToPath(new URL("./skills/' +
      name +
      '/SKILL.md",import.meta.url));export default {id:"' +
      name +
      '",async setup(ctx){await ctx.skill.transform(e=>e.add({name:"' +
      name +
      '",id:"' +
      name +
      '",description:"Check ' +
      name +
      ' version ' +
      v +
      '",path:file,content:readFileSync(file,"utf8")}))}};',
  );
  put('.claude-plugin/plugin.json', data);
  put('.codex-plugin/plugin.json', { ...data, skills: './skills/' });
  if (id !== 'hermes') put('plugin.json', data);
  put('plugin.yaml', 'name: ' + name + '\nversion: ' + v + '\nauthor: Test\ndescription: Test-only local plugin\n');
  put('__init__.py', 'def register(ctx):\n    pass\n');
  return folder;
}
export function local(p) {
  const rel = path.relative(
    path.toNamespacedPath(fs.realpathSync(root)),
    path.toNamespacedPath(fs.realpathSync(p)),
  );
  return !!rel && !rel.startsWith('..') && !path.isAbsolute(rel);
}
export function digest(dir) {
  const h = createHash('sha256');
  function walk(d) {
    for (const file of fs.readdirSync(d, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const p = path.join(d, file.name);
      if (file.isSymbolicLink()) h.update(file.name + fs.readlinkSync(p));
      else if (file.isDirectory()) walk(p);
      else if (file.isFile() && !/\.log$|\.lock$|\.tmp$/.test(file.name))
        h.update(path.relative(dir, p)).update(fs.readFileSync(p));
    }
  }
  walk(dir);
  return h.digest('hex');
}
export const report = { id, kind, steps: [], commands: [], started: new Date().toISOString() };
const summary = path.join(root, 'plugin-results.json');
export const clean = (s) =>
  String(s)
    .replaceAll(root, '<run>')
    .replaceAll(path.dirname(exe), '<app>')
    .replace(/https?:\/\/[^\s]+/gi, '<URL>')
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+/g, '<mail>')
    .replace(/[A-Za-z0-9_-]{35,}/g, '<id>')
    .slice(0, 660);
export function verdict(test, state, detail = '') {
  const row = { test, state, ...(detail ? { detail: clean(detail) } : {}) };
  report.steps.push(row);
  write(summary, report);
  console.log(id, test, state, row.detail || '');
  if (state === 'FAIL' || state === 'BLOCKED') process.exitCode = 1;
}
export function assert(ok, msg) {
  if (!ok) throw Error(msg);
}
export function step(test, f) {
  try {
    const detail = f();
    verdict(test, 'PASS', typeof detail === 'string' ? detail : '');
    return true;
  } catch (e) {
    verdict(test, 'FAIL', e.message);
    return false;
  }
}
export function call(action, input = {}, refusal = false) {
  const t = performance.now();
  const p = spawnSync(exe, ['plugins', action, '--input', '-'], {
    cwd: work,
    env,
    input: JSON.stringify(input),
    encoding: 'utf8',
    windowsHide: true,
    timeout: id === 'hermes' ? 350000 : 150000,
    maxBuffer: 16000000,
  });
  const ms = Math.round(performance.now() - t);
  report.commands.push({ action, ms, exit: p.status });
  if (p.error) throw Error(action + ' ' + p.error.code);
  const err = clean(p.stderr || '');
  if (refusal) {
    assert(p.status !== 0 && p.status !== null && err, action + ' expected an explicit refusal');
    return err;
  }
  if (p.status !== 0) throw Error(action + ' ' + err);
  try {
    return JSON.parse(p.stdout, (_, v, ctx) =>
      typeof v === 'number' && Number.isInteger(v) && !Number.isSafeInteger(v) ? JSON.rawJSON(ctx.source) : v,
    );
  } catch {
    throw Error(action + ' invalid JSON output');
  }
}
export const registry = () => call('registry');
export const edit = (act, p, refuse = false) => call(act, { revision: registry().revision, ...p }, refuse);
export const save = (name, targets, fields = {}) =>
  edit('save_plugin', { plugin: { ...spec(name, targets), ...fields } });
export const check = (p = {}) => edit('check', p).plan;
export function planOK(plan, allowed) {
  assert(plan && Array.isArray(plan.operations), 'No plan');
  assert(!plan.blockers?.length, JSON.stringify(plan.blockers));
  for (const op of plan.operations) {
    assert(
      op.target_id === 'main' && allowed.includes(op.kind),
      'Unexpected operation ' + op.kind + ' on ' + op.target_id,
    );
    if (op.plugin_id) assert([alpha, beta].includes(op.plugin_id), 'Unexpected plugin ' + op.plugin_id);
  }
  return plan.operations;
}
export function apply(plan, allowed, options = {}) {
  const ops = planOK(plan, allowed);
  assert(ops.length > 0, 'Missing ' + allowed.join('/'));
  const res = call('apply', { plan_id: plan.id, ...options });
  assert(!res.errors?.length, JSON.stringify(res.errors));
  return res;
}
export function inventory(doc = call('scan')) {
  const s = doc.snapshot ?? doc;
  const row = (s.inventory ?? s.inventories ?? []).find((i) => i.target_id === 'main');
  assert(row?.complete, row?.error || 'Inventory incomplete');
  return row.plugins;
}
export function installed(name, v, items = inventory()) {
  const a = items.filter(
    (p) => p.registry_id === name || p.name === name || p.id === name || p.id?.startsWith(name + '@'),
  );
  assert(
    a.length === 1 && a[0].managed && a[0].version === v,
    'Expected one managed ' +
      name +
      ' ' +
      v +
      ' got ' +
      JSON.stringify(items.map((x) => [x.name, x.version, x.managed, x.enabled])),
  );
  const p = a[0].path;
  if (p && fs.existsSync(p)) {
    assert(local(p), 'Installed outside test directory');
    assert(fs.readFileSync(path.join(p, 'stamp.txt'), 'utf8') === v, 'Wrong version on disk');
  }
  return a[0];
}
export function finish() {
  report.ended = new Date().toISOString();
  write(summary, report);
}
