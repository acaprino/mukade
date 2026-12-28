// Verify installation discovery, local stores, original answers and two-way transfer.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { lab, ids, root, work, env, harnesses, write, run, read, lines } from './profiles.mjs';

const result = { release: run(['--version']).out.trim(), stores: [], hops: [] };
const store = (id) => env[harnesses[id][1]];
const known = {
  antigravity: ['antigravity/source/antigravity-cli', '3f72cf51-666b-4a7c-a08f-1ade2eaafa0f'],
  antigravity_ide: ['antigravity/source/antigravity-cli', '3f72cf51-666b-4a7c-a08f-1ade2eaafa0f'],
  vscode_copilot: ['vscode_copilot/source', 'd94ed50d-af20-439a-ac2a-593b1d195439'],
};
const files = path.join(lab, 'src', 'fixtures');
const mark = (id) => path.join(root, id + '.fixture');
for (const [id, [source]] of Object.entries(known)) {
  if (
    !ids.includes(id) ||
    fs.readdirSync(store(id)).length ||
    fs.existsSync(path.join(root, 'question.txt')) ||
    (fs.existsSync(path.join(root, '.mode')) && fs.readFileSync(path.join(root, '.mode'), 'utf8') === 'native')
  )
    continue;
  for (const name of fs.readdirSync(path.join(files, source)))
    fs.cpSync(path.join(files, source, name), path.join(store(id), name), {
      recursive: true,
      errorOnExist: true,
      force: false,
    });
  write(mark(id), source);
}
const inventory = run(['harnesses', '--json']);
if (inventory.json?.schema !== 'mukade.harnesses/1') throw Error('Inventory did not finish');
result.inventoryMs = inventory.ms;
const sources = {};
for (const id of ids) {
  const item = inventory.json.harnesses.find((x) => x.harness === id);
  const sample = !!known[id] && fs.existsSync(mark(id));
  const listing = run(['list', id]);
  const rows = listing.code === 0 ? lines(listing.out) : [];
  const row = sample ? rows.find((r) => r.id === known[id][1]) : rows.find((r) => !r.unreadable);
  const check = row ? read(id, row.id, sample ? [] : ['MUKADEQA', '107']) : { ok: false, stage: 'missing-session' };
  const entry = {
    id,
    version: item?.version,
    found: !!item?.executable && fs.existsSync(item.executable.path),
    source: sample ? (id === 'antigravity_ide' ? 'shared CLI schema fixture' : 'fixture') : 'test profile',
    ...check,
  };
  if (check.ok) sources[id] = row.id;
  if (id === 'antigravity' && env.MUKADE_AGY_EXE) {
    const p = spawnSync(env.MUKADE_AGY_EXE, ['conversations', 'list'], {
      env,
      cwd: work,
      timeout: 45000,
      windowsHide: true,
      encoding: 'utf8',
    });
    entry.nativeList = p.status === 0 && !!row && p.stdout.includes(row.id);
  }
  result.stores.push(entry);
  console.log(JSON.stringify(entry));
}
for (const [from, to] of [
  ['claude_code', 'codex'],
  ['codex', 'claude_code'],
  ['vscode_copilot', 'pi'],
  ['antigravity_ide', 'pi'],
  ['antigravity', 'pi'],
]) {
  if (!ids.includes(from) || !ids.includes(to)) continue;
  const dir = path.join(root, 'transfers', from + '-to-' + to);
  const destination = path.join(dir, 'destination');
  const record = { from, to, ok: false };
  if (sources[from]) {
    fs.mkdirSync(destination, { recursive: true });
    const h = run([
      'hop',
      from,
      sources[from],
      to,
      '--root',
      store(from),
      '--dest-root',
      destination,
      '--cwd',
      work,
      '--manifest',
      path.join(dir, 'receipt.json'),
    ]);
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
    record.ms = h.ms;
    record.exit = h.code;
    if (h.code === 0 && receipt?.id) {
      write(path.join(dir, 'last-session.txt'), receipt.id);
      const dump = run(['dump', to, receipt.id, '--root', destination]);
      const list = run(['list', to, '--root', destination]);
      const row = lines(list.out).find((r) => r.id === receipt.id);
      record.hasTitle = !!row?.title;
      record.messages = dump.json?.messages?.length || 0;
      const body = JSON.stringify(dump.json?.messages ?? []);
      record.ok =
        !!row &&
        dump.code === 0 &&
        record.messages > 0 &&
        (known[from] ? true : body.includes('MUKADEQA') && body.includes('107'));
    }
  }
  result.hops.push(record);
  console.log(JSON.stringify(record));
}
write(path.join(root, 'checks.json'), result);
if (result.stores.some((s) => !s.ok || !s.found || s.nativeList === false) || result.hops.some((p) => !p.ok))
  process.exitCode = 1;
