// CLI -> installed harness -> local synthetic provider. Never read or forward a provider key.
import fs from 'node:fs';
import { once } from 'node:events';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { env, exe, harnesses, ids, root, work, write, read, options } from './profiles.mjs';
import { configureHarness } from './harness-config.mjs';
const allowed = ['claude_code', 'codex', 'opencode', 'pi', 'deepseek_harness', 'hermes'];
const selected = options.only ? ids : allowed;
if (selected.some((id) => !allowed.includes(id))) throw Error('A loopback provider override is required');
const file = path.join(root, 'connector-harness.json');
if (fs.readdirSync(env.MUKADE_DATA_DIR).length || fs.existsSync(file) || !options.run.startsWith('conn-'))
  throw Error('Use an unused --run conn-... and a test lab');
if (options.native || options.live || options.bridge) throw Error('Loopback only');
const mock = ['mock-model.mjs', '../../mock-model.mjs']
  .map((p) => new URL(p, import.meta.url))
  .find((u) => fs.existsSync(u));
if (!mock) throw Error('Missing mock-model.mjs');
const { startMock } = await import(mock.href);
const capture = path.join(root, 'connector-qa-wire.jsonl');
const report = { mode: 'loopback', started: new Date().toISOString(), rows: [] };
write(file, report);
if (spawnSync('git', ['init', '--quiet'], { cwd: work, env, windowsHide: true }).status !== 0)
  throw Error('git init failed');
const server = await startMock(capture);
const segments = (x) =>
  typeof x === 'string' ? [x] : !x || typeof x !== 'object' ? [] : Object.values(x).flatMap(segments);
try {
  for (const id of selected) {
    let session;
    for (const size of options.resume ? ['short', 'resume', 'long'] : ['short', 'long']) {
      const row = { id, size, ok: false };
      const big = size === 'long',
        resume = size === 'resume';
      const token = 'QA_' + id + '_' + row.size;
      const prompt =
        token +
        ' FIRST π 道 🧪\n' +
        (big ? 'alpha-b,123 x y. '.repeat(2048) : 'CSV "a,b"\t {"value":"€"}') +
        '\n' +
        token +
        ' LAST';
      const system =
        'SYSTEM_' + token + '\n' + (big ? 'Policy local. '.repeat(260) : 'Answer only. ') + 'ENDSYSTEM';
      row.promptBytes = Buffer.byteLength(prompt);
      row.systemBytes = Buffer.byteLength(system);
      try {
        if (!env[harnesses[id][3]]) throw Error('Missing executable');
        if (resume && !session) throw Error('No session');
        const extra = {};
        const flags = configureHarness(id, extra, {
          options: { bridge: server.url, oneshot: options.oneshot },
          api: server.url,
          secret: 'qa-local-only',
          claude: 'anthropic/claude-haiku-4.5',
          model: 'openai/gpt-4.1-mini',
        });
        const sysfile = path.join(root, 'system.txt'),
          question = path.join(root, 'question.txt');
        write(sysfile, system);
        write(question, prompt);
        const started = Date.now();
        const start = performance.now();
        const c = spawn(
          exe,
          [
            'ask',
            id,
            '--no-tools',
            '--timeout',
            '210',
            '--json',
            '--cwd',
            work,
            ...(resume ? ['--session', session] : ['--system-file', sysfile]),
            '--prompt-file',
            big ? question : '-',
            ...flags,
          ],
          { cwd: work, env: { ...env, ...extra }, windowsHide: true, timeout: 245000 },
        );
        const stdout = [];
        c.stdout.on('data', (b) => stdout.push(b));
        c.stderr.resume();
        c.stdin.on('error', () => {});
        c.stdin.end(big ? '' : prompt);
        [row.exit] = await once(c, 'close');
        row.ms = Math.round(performance.now() - start);
        const answer = JSON.parse(Buffer.concat(stdout).toString('utf8') || '{}');
        row.error = answer.error?.kind;
        row.answer = /^MOCK-REPLY \d+ messages$/.test(answer.text?.trim() || '');
        row.session = !!answer.session_id;
        if (size === 'short') session = answer.session_id;
        if (resume) row.sameSession = answer.session_id === session;
        const wire = fs.existsSync(capture)
          ? fs.readFileSync(capture, 'utf8').trim().split('\n').filter(Boolean).map(JSON.parse)
          : [];
        const match = wire.filter(
          (r) =>
            /\/(messages|responses|chat\/completions)$/.test(r.path) &&
            segments(r.body).some((t) => t.includes(token + ' FIRST')),
        );
        row.requests = match.length;
        // A client can issue a later title request containing a quoted copy of the input.
        const has = (r, value) => segments(r.body).some((t) => t.replaceAll('\r\n', '\n').includes(value));
        const exact = match.filter((r) => has(r, prompt));
        const actual =
          exact.find((r) => has(r, resume ? 'QA_' + id + '_short LAST' : system)) ||
          exact.find((r) => r.body.stream) ||
          exact[0] ||
          match[0];
        row.parts = match.map((r) =>
          segments(r.body)
            .filter((t) => t.includes(token))
            .map((t) => ({
              bytes: Buffer.byteLength(t),
              first: t.includes(token + ' FIRST'),
              last: t.includes(token + ' LAST'),
              system: t.includes('SYSTEM_' + token),
              endSystem: t.includes('ENDSYSTEM'),
              breaks: (t.match(/\n/g) || []).length,
              escaped: t.includes('\\n'),
              tab: t.includes('\t'),
              repeats: t.split('alpha-b,123 x y. ').length - 1,
              unicode: t.includes('π 道 🧪'),
            })),
        );
        if (actual) row.beforeRequestMs = Date.parse(actual.time) - started;
        row.route = actual?.path;
        row.stream = actual?.body.stream === true;
        row.tools = actual?.body.tools?.length ?? 0;
        const text = segments(actual?.body).map((t) => t.replaceAll('\r\n', '\n'));
        row.userExact = text.some((s) => s.includes(prompt));
        if (!resume) row.systemExact = text.some((s) => s.includes(system));
        if (resume)
          row.priorTurn =
            text.some((s) => s.includes('QA_' + id + '_short LAST')) && text.some((s) => s.includes('MOCK-REPLY'));
        row.stored =
          row.session &&
          read(id, answer.session_id, [
            token + ' FIRST',
            token + ' LAST',
            'MOCK-REPLY',
            ...(resume ? ['QA_' + id + '_short LAST'] : []),
          ]);
        row.readback = !!row.stored?.ok;
        row.ok =
          row.exit === 0 &&
          answer.ok &&
          row.answer &&
          row.readback &&
          row.userExact &&
          (resume ? row.sameSession && row.priorTurn : row.systemExact);
      } catch (e) {
        row.error = e.code || e.name;
      }
      report.rows.push(row);
      write(file, report);
      console.log(JSON.stringify(row));
    }
  }
} finally {
  await server.close();
  if (fs.existsSync(capture)) fs.unlinkSync(capture);
}
report.ended = new Date().toISOString();
write(file, report);
if (report.rows.some((x) => !x.ok)) process.exitCode = 1;
