// The only network destination configured here is a loopback llama-server started by local-model.ps1.
import path from 'node:path';
import fs from 'node:fs';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import http from 'node:http';
import { exe, work } from './profiles.mjs';
import { options, env, root, write, run } from './profiles.mjs';
const port = Number(options.port);
if (!Number.isInteger(port) || port < 1024 || port > 65535 || !options.run.startsWith('conn-'))
  throw Error('Use local-model.ps1');
const origin = 'http://127.0.0.1:' + port + '/v1';
import { roomCheck } from './connector-room.mjs';
let wire = {},
  answer;
// Measure the very same reply Mukade sees. Never persist prompt or response bodies.
const probe = http.createServer(async (req, res) => {
  try {
    if (req.url != '/v1/chat/completions' || req.method !== 'POST') throw Error();
    const parts = [];
    for await (const b of req) parts.push(b);
    const body = Buffer.concat(parts);
    const t = performance.now();
    const upstream = await fetch(origin + '/chat/completions', {
      method: 'POST',
      body,
      headers: { 'content-type': 'application/json' },
      redirect: 'error',
      signal: AbortSignal.timeout(85000),
    });
    const data = await upstream.text();
    const value = JSON.parse(data),
      choice = value.choices?.[0];
    const raw = choice?.message?.content;
    answer = raw?.trim();
    wire = {
      serverMs: Math.round(performance.now() - t),
      status: upstream.status,
      finish: choice?.finish_reason,
      serverBytes: Buffer.byteLength(raw || ''),
      blank: !raw?.trim(),
      outputLimit: JSON.parse(body).max_tokens,
      timeInputMs: value.timings?.prompt_ms,
      timeOutputMs: value.timings?.predicted_ms,
      contextExceeded: value.error?.type === 'exceed_context_size_error',
    };
    res.writeHead(upstream.status, { 'Content-Type': 'application/json' });
    res.end(data);
  } catch {
    res.writeHead(502);
    res.end();
  }
});
probe.listen(0, '127.0.0.1');
await once(probe, 'listening');
probe.unref();
const url = 'http://127.0.0.1:' + probe.address().port + '/v1';
const file = path.join(root, 'inference.json');
if (fs.existsSync(file) || fs.readdirSync(env.MUKADE_DATA_DIR).length) throw Error('Choose a new run');
const doc = { started: new Date().toISOString(), rows: [] };
const record = (label, r, ok, notes = {}) => {
  const x = r.json;
  const row = {
    label,
    ok: !!ok,
    ms: r.ms,
    exit: r.code,
    kind: x?.error?.kind,
    usage: x?.usage,
    truncated: x?.truncated,
    structuredVia: x?.structured_via,
    textBytes: Buffer.byteLength(x?.text || ''),
    ...notes,
  };
  doc.rows.push(row);
  write(file, doc);
  console.log(JSON.stringify(row));
};
const list = run(['models', 'remote', '--base-url', origin, '--json']);
const id = list.json?.harnesses?.[0]?.models?.[0]?.id;
if (!['lab-qwen', 'lab-smol'].includes(id)) throw Error('No matching local test model');
doc.model = id;
record('models', list, list.code === 0);
const add = run([
  'endpoints',
  'add',
  'local',
  '--protocol',
  'openai-chat',
  '--base-url',
  url,
  '--model',
  id,
  '--context-window',
  '4096',
  '--max-output',
  '48',
]);
record('save', add, add.code === 0);
const exact = 'Reply with the single word LIME. No other text.';
const ask = async (label, prompt, extra = [], expected = 'success') => {
  const input = path.join(root, 'request.txt');
  write(input, prompt);
  wire = {};
  const start = performance.now();
  const c = spawn(
    exe,
    ['ask', 'remote', '--endpoint', 'local', '--json', '--timeout', '80', '--prompt-file', input, ...extra],
    { cwd: work, env, timeout: 100000, windowsHide: true },
  );
  c.stdin.end();
  c.stderr.resume();
  const parts = [];
  c.stdout.on('data', (b) => parts.push(b));
  const [code] = await once(c, 'close');
  const r = {
    code,
    ms: Math.round(performance.now() - start),
    json: JSON.parse(Buffer.concat(parts).toString() || '{}'),
  };
  const text = r.json?.text?.trim();
  const success = r.code === 0 && r.json?.ok && !!text;
  let ok =
    expected === 'refuse'
      ? r.code === 4 && r.json?.ok === false && wire.status === 400 && wire.contextExceeded
      : success;
  if (expected === 'schema') {
    try {
      ok = success && typeof JSON.parse(text).fruit === 'string';
    } catch {
      ok = false;
    }
  }
  if (expected !== 'refuse') ok = ok && wire.status === 200 && !wire.blank;
  if (label === 'one-token')
    ok = ok && r.json?.truncated && r.json?.usage?.output_tokens === 1 && wire.outputLimit === 1;
  record(label, r, ok, {
    wire,
    promptBytes: Buffer.byteLength(prompt),
    behavior: expected,
    ...(expected === 'success' && label !== 'one-token' ? { exactLime: text === 'LIME' } : {}),
  });
};
await ask('simple', exact);
await ask('system', 'What is the word?', ['--system', exact]);
await ask('unicode', 'Città, 症, ◇, 🌊. ' + exact);
await ask('context-1k', 'one '.repeat(1024) + exact);
await ask('context-3k', 'one '.repeat(3072) + exact);
await ask('one-token', 'Write an essay about trees.', ['--max-tokens', '1']);
await ask(
  'structured',
  'Give a fruit in the fruit field.',
  [
    '--schema',
    JSON.stringify({
      type: 'object',
      properties: { fruit: { type: 'string' } },
      required: ['fruit'],
      additionalProperties: false,
    }),
  ],
  'schema',
);
await ask('over-context', 'one '.repeat(5200) + exact, [], 'refuse');
await ask('recovery', exact);
wire = {};
answer = undefined;
await roomCheck(id, exact, record, () => ({ wire, answer }));
probe.close();
if (env.MUKADE_PI_EXE) {
  write(path.join(env.PI_CODING_AGENT_DIR, 'models.json'), {
    providers: {
      qa: {
        baseUrl: origin,
        api: 'openai-completions',
        apiKey: 'LOCAL_QA_KEY',
        models: [{ id, name: id, reasoning: false, input: ['text'], contextWindow: 4096, maxTokens: 40 }],
      },
    },
  });
  write(path.join(env.PI_CODING_AGENT_DIR, 'settings.json'), {
    defaultProvider: 'qa',
    defaultModel: id,
    quietStartup: true,
  });
  const r = run(
    [
      'ask',
      'pi',
      '--provider',
      'qa',
      '--model',
      id,
      '--json',
      '--timeout',
      '100',
      '--no-tools',
      '--ephemeral',
      exact,
    ],
    120000,
    { LOCAL_QA_KEY: 'qa-local-only' },
  );
  record('pi-local', r, r.code === 0 && r.json?.ok && r.json?.text?.trim(), {
    exactLime: r.json?.text?.trim() === 'LIME',
  });
}
doc.ended = new Date().toISOString();
write(file, doc);
if (doc.rows.some((x) => !x.ok)) process.exitCode = 1;
