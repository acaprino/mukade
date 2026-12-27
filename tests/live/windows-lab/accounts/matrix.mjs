// Read back all ordered pairs of genuine QA sessions without contacting a model.
import fs from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { spawnSync } from 'node:child_process';
import { ids, root, work, env, harnesses, run, lines, write, options } from './profiles.mjs';

const clients = ids.filter((id) => !['vscode_copilot', 'antigravity_ide', 'antigravity'].includes(id));
if (clients.length < 2) throw Error('Choose at least two clients');
if (options.titles && !clients.includes('codex')) throw Error('The title regression requires Codex');
const dir = fs.mkdtempSync(path.join(root, 'matrix-'));
const store = (id) => env[harnesses[id][1]];
const source = {};
for (const id of clients) {
  const l = run(['list', id]);
  if (l.code !== 0) continue;
  for (const row of lines(l.out)) {
    if (row.unreadable) continue;
    const d = run(['dump', id, row.id]);
    const data = JSON.stringify(d.json?.messages ?? []);
    const tag = data.match(/MUKADEQA [0-9a-f]{8} [a-z_]+/u)?.[0];
    if (tag?.endsWith(' ' + id) && data.includes('107')) {
      source[id] = { sid: row.id, tag };
      break;
    }
  }
}
function initOpencode(target) {
  const vars = {
    ...env,
    OPENCODE_DB: target,
    XDG_DATA_HOME: path.join(dir, 'data'),
    XDG_STATE_HOME: path.join(dir, 'state'),
  };
  // Only fixed switches are passed to cmd. No project/session content is interpolated.
  const cmd = spawnSync(process.env.ComSpec, ['/d', '/c', '"%MUKADE_OPENCODE_EXE%" session list --standalone'], {
    env: vars,
    cwd: work,
    windowsHide: true,
    windowsVerbatimArguments: true,
    timeout: 60000,
  });
  if (cmd.status !== 0 || !fs.existsSync(target)) return;
  const db = new DatabaseSync(target, { readOnly: true });
  try {
    const rows = db.prepare('select id,worktree from project').all();
    return (
      rows.find((r) => path.resolve(r.worktree).toLowerCase() === work.toLowerCase())?.id ??
      rows.find((r) => r.id === 'global')?.id
    );
  } finally {
    db.close();
  }
}
const results = [];
const db = path.join(dir, 'opencode.db');
const project = clients.includes('opencode') ? initOpencode(db) : null;
function test(from, to) {
  const rec = { from, to, ok: false };
  if (!source[from]) return { ...rec, stage: 'missing-source' };
  if (to === 'opencode' && !project) return { ...rec, stage: 'missing-project' };
  const folder = path.join(dir, from + '-to-' + to);
  const destination = to === 'opencode' ? db : path.join(folder, 'destination');
  fs.mkdirSync(to === 'opencode' ? folder : destination, { recursive: true });
  const extra = to === 'opencode' ? ['--project-id', project] : [];
  const vars = { [harnesses[to][1]]: destination };
  const h = run(
    [
      'hop',
      from,
      source[from].sid,
      to,
      '--root',
      store(from),
      '--dest-root',
      destination,
      '--cwd',
      work,
      '--manifest',
      path.join(folder, 'receipt.json'),
      ...extra,
    ],
    225000,
    vars,
  );
  rec.ms = h.ms;
  rec.exit = h.code;
  const receipt =
    h.json ||
    h.out
      .split(/\r?\n/)
      .reverse()
      .map((l) => {
        try {
          return JSON.parse(l);
        } catch {
          return null;
        }
      })
      .find((x) => x?.id);
  if (h.code !== 0 || !receipt?.id) return { ...rec, stage: 'hop' };
  const l = run(['list', to, '--root', destination], 90000, vars);
  const row = l.code === 0 && lines(l.out).find((r) => r.id === receipt.id);
  if (!row) return { ...rec, stage: 'list' };
  rec.hasTitle = !!row.title;
  const d = run(['dump', to, receipt.id, '--root', destination], 90000, vars);
  const messages = d.json?.messages ?? [];
  const body = JSON.stringify(messages);
  return {
    ...rec,
    stage: 'dump',
    messages: messages.length,
    ok: d.code === 0 && messages.length >= 2 && body.includes(source[from].tag) && body.includes('107'),
  };
}
for (const from of clients)
  for (const to of clients) {
    if (from === to) continue;
    if (options.titles && to !== 'codex' && !(from === 'codex' && to === 'opencode')) continue;
    const r = test(from, to);
    if (options.titles && r.ok && !r.hasTitle) {
      r.ok = false;
      r.stage = 'missing-title';
    }
    results.push(r);
    console.log(JSON.stringify(r));
    write(path.join(dir, 'pairs.json'), results);
  }
write(path.join(root, options.titles ? 'matrix-titles.json' : 'matrix.json'), results);
if (results.some((r) => !r.ok)) process.exitCode = 1;
