// Black-box tests of Mukade's actual process, HTTP adapters and catalog. No upstream API calls.
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { once } from 'node:events';
import { execFile } from 'node:child_process';
import { randomUUID, createHash } from 'node:crypto';
import { parseArgs } from 'node:util';
const { values: arg } = parseArgs({
  options: { exe: { type: 'string' }, out: { type: 'string' }, catalog: { type: 'string' } },
});
if (!arg.exe || !arg.out) throw Error('Use --exe PATH --out FRESH_DIR [--catalog models.dev.json]');
const exe = fs.realpathSync(arg.exe),
  out = path.resolve(arg.out);
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.mkdirSync(out, { mode: 0o700 });
function dir(name) {
  const d = path.join(out, name);
  fs.mkdirSync(d, { mode: 0o700 });
  return d;
}
const home = dir('home'),
  tmp = dir('temp'),
  data = dir('data');
const key = 'push-' + randomUUID(),
  pass = randomUUID() + randomUUID();
const doc = {
  started: new Date().toISOString(),
  os: process.platform,
  node: process.version,
  sha256: createHash('sha256').update(fs.readFileSync(exe)).digest('hex'),
  rows: [],
};
const sidecar = path.join(path.dirname(exe), 'mukade-chat.exe');
if (process.platform === 'win32' && fs.existsSync(sidecar))
  doc.sidecarSha256 = createHash('sha256').update(fs.readFileSync(sidecar)).digest('hex');
const file = path.join(out, 'connector.json');
function save() {
  fs.writeFileSync(file, JSON.stringify(doc, null, 2));
}
let seen = [],
  script;
const server = http.createServer(async (req, res) => {
  try {
    const chunks = [];
    for await (const b of req) chunks.push(b);
    const raw = Buffer.concat(chunks).toString('utf8');
    const url = new URL(req.url, 'http://127.0.0.1');
    const r = {
      url,
      path: url.pathname,
      method: req.method,
      headers: req.headers,
      body: raw ? JSON.parse(raw) : {},
    };
    seen.push(r);
    const {
      status = 200,
      json,
      raw: direct,
      delay = 0,
      split = false,
      headers = {},
    } = await script(r, seen.length);
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    const b = Buffer.from(direct ?? JSON.stringify(json));
    res.writeHead(status, { 'content-type': 'application/json', ...headers });
    if (split) {
      let i = b.indexOf('🧪') + 1;
      res.write(b.subarray(0, i));
      await new Promise((resolve) => setTimeout(resolve, 18));
      res.end(b.subarray(i));
    } else res.end(b);
  } catch {
    res.writeHead(500);
    res.end();
  }
});
server.listen(0, '127.0.0.1');
await once(server, 'listening');
server.unref();
const origin = 'http://127.0.0.1:' + server.address().port,
  base = origin + '/v1';
const env = {
  ...Object.fromEntries(
    Object.entries(process.env).filter(([k]) =>
      /^(systemroot|windir|comspec|path|pathext|systemdrive|os|programdata|programfiles|processor_architecture)$/i.test(
        k,
      ),
    ),
  ),
  HOME: home,
  USERPROFILE: home,
  APPDATA: dir('roaming'),
  LOCALAPPDATA: dir('local'),
  TMP: tmp,
  TEMP: tmp,
  TMPDIR: tmp,
  MUKADE_DATA_DIR: data,
  MUKADE_MODELS_URL: origin + '/api.json',
  MUKADE_MODELS_SYNC: 'off',
  NO_PROXY: '*',
  MUKADE_VAULT_PASSPHRASE: pass,
  QA_KEY: key,
};
function run(args, input = '', extra = {}) {
  const t = performance.now();
  return new Promise((resolve) => {
    const child = execFile(
      exe,
      args,
      { cwd: home, env: { ...env, ...extra }, windowsHide: true, timeout: 25000, maxBuffer: 16000000 },
      (err, stdout, stderr) => {
        let x;
        try {
          x = JSON.parse(stdout);
        } catch {}
        const leak = [key, pass].some((v) => stdout.includes(v) || stderr.includes(v));
        resolve({ ms: Math.round(performance.now() - t), code: err?.code ?? (err ? -1 : 0), x, leak });
      },
    );
    child.stdin?.on('error', () => {});
    child.stdin?.end(input);
  });
}
const chat = (text, reason = 'stop') => ({
  model: 'test-model',
  choices: [{ index: 0, message: { role: 'assistant', content: text }, finish_reason: reason }],
  usage: {
    prompt_tokens: 1000,
    prompt_tokens_details: { cached_tokens: 640 },
    completion_tokens: 12,
    total_tokens: 1012,
  },
});
const strings = (x) =>
  typeof x === 'string' ? [x] : !x || typeof x !== 'object' ? [] : Object.values(x).flatMap(strings);
const argKey = (p) => (['omlx', 'ollama'].includes(p) ? [] : ['--key-env', 'QA_KEY']);
const target = (p = 'openai-chat', model = 'test-model') => [
  '--protocol',
  p,
  '--base-url',
  base,
  '--model',
  model,
  ...argKey(p),
];
const ask = (args = [], p = 'openai-chat', m) => ['ask', 'remote', '--json', ...target(p, m), ...args];
const saved = (name, ...flags) => ['ask', 'remote', '--json', '--endpoint', name, ...flags];
const ok = (r, text) => r.code === 0 && r.x?.ok === true && r.x?.text === text;
const refused = (r) => [2, 4].includes(r.code) && r.x?.ok === false;
const reply = 'A🧪è # 2',
  user = 'Uè_日本語 🧪\nline two',
  sys = 'Système Ω 🔎';
const normal = { json: chat(reply) };
function record(group, id, r, passTest, notes = {}) {
  const row = {
    group,
    id,
    ok: !!passTest && !r.leak,
    ms: r.ms,
    exit: r.code,
    kind: r.x?.error?.kind,
    leak: r.leak,
    ...notes,
  };
  doc.rows.push(row);
  if (!row.ok) console.log(JSON.stringify(row));
}
async function check(group, id, args, input, wire, judge, extra = {}) {
  seen = [];
  script = typeof wire === 'function' ? wire : () => wire;
  const r = await run(args, input, extra);
  const a = seen[0] || {},
    b = a.body || {};
  let result;
  try {
    result = judge(r, b, a);
  } catch {
    result = false;
  }
  const [yes, notes] = Array.isArray(result) ? result : [result, {}];
  record(group, id, r, yes, { hits: seen.length, ...notes });
  save();
  return r;
}
const one = (r, b) => ok(r, reply) && seen.length === 1;
function route(p, m) {
  const text = reply,
    part = { type: 'text', text },
    role = 'assistant';
  if (p === 'openai-responses')
    return [
      'responses',
      (b) => b.max_output_tokens,
      {
        id: 'r1',
        object: 'response',
        status: 'completed',
        model: m,
        output: [
          {
            type: 'message',
            id: 'm1',
            role,
            status: 'completed',
            content: [{ type: 'output_text', text, annotations: [] }],
          },
        ],
      },
    ];
  if (
    ['anthropic', 'minimax'].includes(p) ||
    (p === 'opencode-go' && m.startsWith('minimax-')) ||
    (p === 'vertex' && m.startsWith('claude-'))
  )
    return [
      p === 'vertex' ? 'publishers/anthropic/models/' + m + ':rawPredict' : 'messages',
      (b) => b.max_tokens,
      {
        id: 'm1',
        type: 'message',
        role,
        model: m,
        content: [part],
        stop_reason: 'end_turn',
        usage: { input_tokens: 10, output_tokens: 1 },
      },
    ];
  if (p === 'gemini' || p === 'vertex')
    return [
      (p === 'vertex' ? 'publishers/google/' : '') + 'models/' + m + ':generateContent',
      (b) => b.generationConfig?.maxOutputTokens,
      { candidates: [{ content: { role: 'model', parts: [{ text }] }, finishReason: 'STOP' }] },
    ];
  if (p === 'gemini-ix')
    return [
      'interactions',
      (b) => b.generation_config?.max_output_tokens,
      { id: 'i1', status: 'completed', steps: [{ type: 'model_output', content: [part] }] },
    ];
  if (p === 'bedrock-api')
    return [
      'model/' + encodeURIComponent(m) + '/converse',
      (b) => b.inferenceConfig?.maxTokens,
      { output: { message: { role, content: [{ text }] } }, stopReason: 'end_turn' },
    ];
  if (p.startsWith('ollama'))
    return ['api/chat', (b) => b.options?.num_predict, { message: { role, content: text }, done: true }];
  if (p === 'cohere') return ['chat', (b) => b.max_tokens, { chat_history: [{ role: 'CHATBOT', message: text }] }];
  return ['chat/completions', (b) => b.max_tokens, chat(text)];
}
function auth(p, h, api) {
  if (!h) return false;
  const names = ['x-goog-api-key', 'x-api-key', 'authorization'].filter((k) => h[k]);
  if (!argKey(p).length) return names.length === 0;
  return (
    names.length === 1 &&
    (p.startsWith('gemini')
      ? h['x-goog-api-key'] === key
      : api === 'messages' || ['minimax', 'anthropic'].includes(p)
        ? h['x-api-key'] === key
        : h.authorization === 'Bearer ' + key)
  );
}
const names = (await run(['endpoints', 'protocols'])).x?.protocols;
if (!names?.includes('openai-chat') || names.length !== 42 || new Set(names).size !== names.length)
  throw Error('Check the protocol list against the 42 known adapters');
doc.protocols = names;
const model = (p) =>
  p === 'vertex' || p.startsWith('gemini')
    ? 'gemini-4-hydrogen'
    : p === 'bedrock-api'
      ? 'amazon.nova-lite-v1:0'
      : 'test-model';
const variants = names.map((p) => [p, model(p), p]);
variants.push(
  ['vertex', 'claude-sonnet-5-5@default', 'vertex-claude'],
  ['opencode-go', 'minimax-m3.1-flash', 'opencode-go-minimax'],
);
for (const [p, m, id] of variants) {
  const [api, cap, json] = route(p, m);
  const fixed = ['zai', 'baidu'].includes(p);
  await check(
    'protocol',
    id,
    ask(['--max-tokens', '512', '--system', sys, '--prompt-file', '-'], p, m),
    user,
    { json },
    (r, b, a) => {
      if (fixed) return [refused(r) && !seen.length, { expected: 'fixed-host refusal' }];
      const fields = strings(b);
      const details = {
        route: a.path === '/v1/' + api && a.method === 'POST',
        auth: auth(p, a.headers, api),
        cap: cap(b) === 512,
        user: fields.some((s) => s.includes(user)),
        system: fields.some((s) => s.includes(sys)),
        answer: one(r),
        session:
          p === 'opencode-go'
            ? /^ses_/.test(a.headers?.['x-opencode-session'])
            : !a.headers?.['x-opencode-session'],
      };
      return [Object.values(details).every(Boolean), details];
    },
  );
}
const discovery = (p) => [
  'models',
  'remote',
  '--json',
  '--protocol',
  p,
  '--base-url',
  p === 'github-copilot' ? origin + '/inference' : base,
  ...argKey(p),
];
const listing = (r) => r.x?.harnesses?.[0]?.models || [];
for (const p of names) {
  const oll = p.startsWith('ollama'),
    g = p.startsWith('gemini'),
    git = p === 'github-copilot';
  const json =
    oll || g || p === 'cohere'
      ? { models: [{ name: g ? 'models/test-model' : 'test-model' }] }
      : git
        ? [{ id: 'test-model' }]
        : { data: [{ id: 'test-model' }] };
  await check('discovery', p, discovery(p), '', { json }, (r, b, a) => {
    if (['zai', 'baidu', 'vertex', 'bedrock-api'].includes(p))
      return [r.code !== 0 && !seen.length, { expected: 'no discovery route' }];
    const route = a.path === (oll ? '/v1/api/tags' : git ? '/catalog/models' : '/v1/models') && a.method === 'GET';
    const match = listing(r)[0]?.id === 'test-model';
    return [
      seen.length === 1 && r.code === 0 && route && match && auth(p, a.headers),
      { route, auth: auth(p, a.headers), match },
    ];
  });
}

const success = (r) => r.code === 0 && seen.length === 0;
const reject = (r) => [1, 2, 4].includes(r.code) && seen.length === 0;
const config = ['--context-window', '4096', '--max-output', '512'];
const add = (name, ...opts) => ['endpoints', 'add', name, ...opts, ...config];
const extra = (o) => ['--extra-body', JSON.stringify(o)];
for (const [p, field, value] of [
  ['openai-chat', 'messages', []],
  ['openai-chat', 'max_tokens', 7],
  ['openai-chat', 'model', 'other'],
  ['openai-responses', 'instructions', 'OTHER'],
  ['openai-responses', 'reasoning', { effort: 'low' }],
  ['gemini', 'generationConfig', { maxOutputTokens: 7 }],
  ['gemini', 'systemInstruction', { parts: [{ text: 'OTHER' }] }],
  ['anthropic', 'output_config', { effort: 'low' }],
  ['gemini', 'toolConfig', { functionCallingConfig: { mode: 'NONE' } }],
  ['ollama', 'options', { num_predict: 7 }],
  ['bedrock-api', 'inferenceConfig', { maxTokens: 7 }],
  ['cohere', 'message', 'OTHER'],
]) {
  const id = 'zz' + field.toLowerCase().replaceAll('_', '');
  const prepared = await run(
    add(id, ...target(p, p === 'anthropic' ? 'claude-sonnet-4-6' : model(p)), ...extra({ [field]: value })),
  );
  if (prepared.code !== 0) {
    record('collision', p + '.' + field, prepared, [1, 2].includes(prepared.code), { blocked: true });
    continue;
  }
  const [, cap, json] = route(p, model(p));
  await check(
    'collision',
    p + '.' + field,
    saved(id, '--system', sys, ...(['reasoning', 'output_config'].includes(field) ? ['--effort', 'high'] : [])),
    user,
    { json },
    (r, b) => {
      const fields = strings(b);
      const info = {
        blocked: false,
        system: fields.some((s) => s.includes(sys)),
        user: fields.some((s) => s.includes(user)),
        limit: cap(b),
        effort: b[field]?.effort,
        included: b[field] !== undefined,
        override: fields.includes('OTHER') || cap(b) === 7 || b[field]?.effort === 'low',
      };
      return [
        one(r) &&
          info.system &&
          info.user &&
          info.limit === 512 &&
          !info.override &&
          !(field === 'toolConfig' && b.toolConfig),
        info,
      ];
    },
  );
}
await check(
  'profile',
  'save',
  add(
    'qa',
    ...target(),
    '--system-mode',
    'prepended',
    '--output-field',
    'max_completion_tokens',
    ...extra({ provider: { only: ['qa'] } }),
  ),
  '',
  normal,
  success,
);
await check('profile', 'duplicate', add('qa', ...target()), '', normal, reject);
await check(
  'profile',
  'override',
  saved('qa', '--model', 'org/other', '--max-tokens', '97', '--system', sys),
  user,
  normal,
  (r, b) =>
    one(r) &&
    b.model === 'org/other' &&
    b.max_completion_tokens === 97 &&
    !b.max_tokens &&
    b.provider?.only?.[0] === 'qa' &&
    b.messages.length === 1 &&
    b.messages[0].content === sys + '\n\n' + user,
);
await check('profile', 'missing-env', saved('qa'), user, normal, reject, { QA_KEY: '' });
await check('profile', 'replace', add('qa', ...target(), '--replace'), '', normal, success);
await check(
  'profile',
  'usage',
  saved('qa'),
  user,
  normal,
  (r, b) =>
    one(r) &&
    b.max_tokens === 512 &&
    r.x.usage?.input_tokens === 360 &&
    r.x.usage?.cache_read_tokens === 640 &&
    r.x.usage?.output_tokens === 12,
);
await check('profile', 'remove', ['endpoints', 'remove', 'qa'], '', normal, success);
await check('profile', 'removed', saved('qa'), user, normal, reject);

// Check a pre-upgrade file without going through the current add command.
const db = path.join(data, 'endpoints.json');
const readDb = () => JSON.parse(fs.readFileSync(db, 'utf8'));
await check('profile', 'legacy-seed', add('legacy', ...target('openai-responses')), '', normal, success);
const db1 = readDb();
db1.endpoints.legacy.extra_body = { instructions: 'OTHER' };
fs.writeFileSync(db, JSON.stringify(db1));
await check(
  'profile',
  'legacy-conflict',
  saved('legacy', '--system', sys),
  user,
  { json: route('openai-responses', 'test-model')[2] },
  reject,
);
await check('profile', 'legacy-list', ['endpoints', 'list'], '', normal, success);
await check('profile', 'repair', add('legacy', ...target('openai-responses'), '--replace'), '', normal, success);
await check(
  'profile',
  'repaired',
  saved('legacy', '--system', sys),
  user,
  { json: route('openai-responses', 'test-model')[2] },
  (r, b) => one(r) && b.instructions === sys,
);
const pathPrompt = path.join(home, 'strada è 🧪.txt'),
  pathSystem = path.join(home, 'sistema 中文.txt');
const rawCases = [
  ['argument', user],
  ['file', user],
  ['multiline', ' <doc>\r\n\t"a,b";x & π\r\n</doc>  \n'],
  ['flags', '--help --system --provider -'],
  ['unicode', 'Città e\u0301 é 🙌🏻 👩‍💻 עברית العربية 日本語 你好'],
  ['bom', '\uFEFF' + user],
  ['json', JSON.stringify({ a: '\n 🌍\\', b: [1, 2, null], c: '<v>xx</v>' })],
  ['markdown', '|x|y|\n|-|-|\n|1|2|\n' + '~~~js\nconst f = () => "\\n"\n~~~'],
  ...[1, 8191, 8192, 32767, 32768, 65536, 262144, 1048576, 4194304].map((n) => [
    'stdin-' + n,
    'A'.repeat(n - 1) + 'Z',
  ]),
];
for (const [id, prompt] of rawCases) {
  const flags = id === 'argument' ? [prompt] : ['--prompt-file', id === 'file' ? pathPrompt : '-'];
  if (id === 'file') fs.writeFileSync(pathPrompt, prompt);
  await check('prompt', id, ask(flags), id === 'argument' || id === 'file' ? '' : prompt, normal, (r, b) => {
    const sent = b.messages?.at(-1)?.content;
    return [
      one(r) && sent === prompt,
      { bytes: Buffer.byteLength(prompt), sent: Buffer.byteLength(sent || ''), exact: sent === prompt },
    ];
  });
}
const longSystem = sys + '😀'.repeat(65536);
fs.writeFileSync(pathSystem, longSystem);
await check('prompt', 'system-file', ask(['--system-file', pathSystem]), user, normal, (r, b) => [
  one(r) && b.messages[0].content === longSystem && b.messages[1].content === user,
  { bytes: Buffer.byteLength(longSystem) },
]);
for (const [id, input, flags = []] of [
  ['nul', '1\0二'],
  ['empty', ''],
  ['whitespace', '  \n\t'],
  ['invalid-utf8', Buffer.from([255, 254, 0])],
  ['missing-file', '', ['--prompt-file', path.join(home, 'unknown')]],
  ['dual-prompt', '', ['--prompt-file', pathPrompt, 'also']],
  ['dual-system', user, ['--system', sys, '--system-file', pathSystem]],
  ['invalid-effort', user, ['--effort', 'xzy']],
  ['bad-field', user, ['--output-field', 'invalid']],
  ['zero-budget', user, ['--max-tokens', '0']],
  ['invalid-schema', user, ['--schema', '{bad']],
  ['incompatible', user, ['--endpoint', 'legacy']],
  ['tool-conflict', user, ['--no-tools', '--mcp', base]],
])
  await check('invalid', id, ask(flags), input, normal, reject);
for (const n of [1, 32768, 262144, 1048576, 4194304]) {
  const txt = n === 1 ? 'X' : '🧪'.repeat(n / 4);
  await check('reply', 'bytes-' + n, ask(), user, { json: chat(txt) }, (r) => [
    ok(r, txt) && seen.length === 1,
    { bytes: n, received: Buffer.byteLength(r.x?.text || '') },
  ]);
}
await check('reply', 'split-utf8', ask(), user, { ...normal, split: true }, one);
await check('reply', 'reasoning', ask(), user, { json: chat('<think>test</think>\n' + reply) }, one);
await check('reply', 'truncated', ask(), user, { json: chat(reply, 'length') }, (r) => one(r) && r.x.truncated);
await check('reply', 'multipart', ask(), user, { json: chat([{ type: 'text', text: reply }]) }, one);
for (const [id, wire] of Object.entries({
  empty: { json: chat('') },
  whitespace: { json: chat(' \t ') },
  null: { json: chat(null) },
  emptyChoices: { json: { choices: [] } },
  reasoningOnly: { json: chat('<think>incomplete', 'length') },
  badJson: { raw: '{!' },
  badHtml: { raw: '<html>ERR</html>' },
  emptyBody: { raw: '' },
  interrupted: { raw: '{"choices":[{"message":' },
  stream: { raw: 'data: [DONE]\n\n', headers: { 'content-type': 'text/event-stream' } },
}))
  await check('reply', id, ask(), user, wire, (r) => refused(r) && seen.length === 1);
for (const status of [301, 302, 307, 400, 401, 403, 404, 408, 409, 413, 422, 429, 500, 502, 503, 504]) {
  await check(
    'http',
    String(status),
    ask(['--timeout', '3']),
    user,
    {
      status,
      json: { error: { message: 'QA ' + key } },
      headers: { location: origin + '/unused', 'retry-after': '1' },
    },
    (r) => refused(r) && seen.length === 1,
  );
}
await check(
  'http',
  'deadline',
  ask(['--timeout', '1']),
  user,
  { ...normal, delay: 1700 },
  (r) => refused(r) && r.x.error.kind === 'timeout' && r.ms < 3000 && seen.length === 1,
);
await check('http', 'no-deadline', ask(['--timeout', '0']), user, { ...normal, delay: 1200 }, one);
await check('http', 'recovery', ask(), user, normal, one);
const schema = JSON.stringify({
  type: 'object',
  properties: { fruit: { type: 'string' } },
  required: ['fruit'],
  additionalProperties: false,
});
const fruit = '{"fruit":"🍋"}';
const structure = (mode) => ['--schema', schema, '--schema-name', 'extract', '--schema-mode', mode];
for (const mode of ['auto', 'strict', 'tool', 'json', 'prompt']) {
  const json =
    mode === 'tool'
      ? {
          choices: [
            {
              index: 0,
              message: {
                role: 'assistant',
                content: null,
                tool_calls: [
                  {
                    id: 'one',
                    type: 'function',
                    function: { name: 'mukade_structured_response', arguments: fruit },
                  },
                ],
              },
              finish_reason: 'tool_calls',
            },
          ],
        }
      : chat(fruit);
  await check('schema', mode, ask(structure(mode)), user, { json }, (r, b) => {
    const actual = r.x?.structured_via;
    const field = b.response_format?.type ?? b.tools?.[0]?.function?.name ?? 'prompt';
    const expect = {
      strict: 'json_schema',
      tool: 'mukade_structured_response',
      json: 'json_object',
      prompt: 'prompt',
    };
    return [
      r.code === 0 &&
        r.x.ok &&
        JSON.parse(r.x.text).fruit === '🍋' &&
        field === expect[actual] &&
        (mode === 'auto' || mode === actual),
      { actual, field },
    ];
  });
}
for (const [id, value] of [
  ['bad-json', 'not-json'],
  ['bad-root', '[]'],
  ['missing-key', '{}'],
  ['broken', '{"fruit":'],
  ['wrong-type', '{"fruit":1}'],
  ['extra-field', '{"fruit":"lime","extra":0}'],
]) {
  await check(
    'schema',
    id,
    ask(structure('strict')),
    user,
    { json: chat(value, id === 'broken' ? 'length' : 'stop') },
    (r) => [
      refused(r) && seen.length === 1,
      {
        accepted: r.x?.ok === true,
        limitation: ['wrong-type', 'extra-field'].includes(id) && ok(r, value) && seen.length === 1 && !r.leak,
      },
    ],
  );
}

// Compare the native structured body, not just the provider's JSON answer.
for (const [p, m, id] of variants) {
  if (['baidu', 'zai'].includes(p)) continue;
  const [api, cap, answer] = route(p, m);
  const json = JSON.parse(JSON.stringify(answer), (k, v) => (v === reply ? fruit : v));
  const unsupported = ['bedrock-api', 'cohere', 'opencode-go-minimax'].includes(id);
  await check(
    'native-schema',
    id,
    ask([...structure('strict'), '--system', sys, '--max-tokens', '512'], p, m),
    user,
    { json },
    (r, b) => {
      if (unsupported)
        return [refused(r) && !seen.length && r.x.error.kind === 'unsupported', { expected: 'unsupported' }];
      const fields = strings(b);
      const notes = {
        structured: r.x?.structured_via === 'strict',
        schema: JSON.stringify(b).includes('"fruit"'),
        system: fields.some((s) => s.includes(sys)),
        prompt: fields.some((s) => s.includes(user)),
        limit: cap(b) === 512,
        answer: ok(r, fruit),
      };
      return [seen.length === 1 && Object.values(notes).every(Boolean), notes];
    },
  );
}
for (const [p, m, id] of variants.filter(([p]) => !['zai', 'baidu'].includes(p))) {
  const [api, cap, json] = route(p, m);
  const unsupported = ['cohere', 'opencode-go-minimax', 'bedrock-api', 'anthropic', 'minimax'].includes(id);
  await check('effort', id, ask(['--effort', 'high', '--max-tokens', '512'], p, m), user, { json }, (r, b) => {
    if (!seen.length)
      return [
        unsupported && refused(r) && r.x.error.kind === 'unsupported',
        { refusal: true, expected: unsupported },
      ];
    const effort = Object.keys(b).filter((k) => /reason|think/i.test(k));
    const signal = JSON.stringify(b).match(
      /"(reasoning_effort|reasoning|thinking(?:Config|_level|_budget)?|think|effort|thinkingLevel)"/i,
    )?.[1];
    return [!unsupported && one(r) && !!signal && cap(b) === 512, { signal, fields: effort, limit: cap(b) }];
  });
}
for (const level of ['zero', 'none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max']) {
  await check('levels', level, ask(['--effort', level]), user, normal, (r, b) => [
    one(r) && b.reasoning_effort === (level === 'zero' ? 'none' : level),
    { actual: b.reasoning_effort },
  ]);
}
for (const id of ['gemini', 'gemini-ix', 'vertex']) {
  await check(
    'levels',
    id + '-minimal',
    ask(['--effort', 'minimal'], id, model(id)),
    user,
    normal,
    (r) => reject(r) && r.x?.error?.kind === 'unsupported',
  );
}

// Stateful tool loop on the wire, with both a native role and a prepended instruction.
for (const mode of ['native', 'prepended']) {
  const name = 'ix-' + mode;
  await check(
    'mcp',
    'save-' + mode,
    add(name, ...target('gemini-ix', model('gemini-ix')), '--system-mode', mode),
    '',
    normal,
    success,
  );
  let turns = [],
    calls = 0;
  await check(
    'mcp',
    'interaction-' + mode,
    saved(name, '--mcp', origin + '/mcp', '--system', sys, '--timeout', '6'),
    user,
    (a) => {
      if (a.path === '/mcp') {
        const { id, method, params } = a.body;
        if (method === 'notifications/initialized') return { status: 202, raw: '' };
        const response = (result) => ({ json: { jsonrpc: '2.0', id, result } });
        if (method === 'initialize')
          return response({
            protocolVersion: params.protocolVersion,
            capabilities: { tools: {} },
            serverInfo: { name: 'example', version: '1' },
          });
        if (method === 'tools/list')
          return response({
            tools: [
              { name: 'status', description: 'Test status', inputSchema: { type: 'object', properties: {} } },
            ],
          });
        if (method === 'tools/call' && params.name === 'status') {
          calls++;
          return response({ content: [{ type: 'text', text: 'QA-RESULT' }] });
        }
        return { status: 405, raw: '' };
      }
      turns.push(a.body);
      if (turns.length === 1)
        return {
          json: {
            id: 'ix-1',
            status: 'requires_action',
            steps: [
              { type: 'thought', signature: 'opaque-signature' },
              { type: 'function_call', name: 'status', id: 'c1', arguments: {} },
            ],
          },
        };
      return { json: route('gemini-ix', 'gemini-4-hydrogen')[2] };
    },
    (r) => {
      const notes = {
        calls,
        turns: turns.length,
        initial: strings(turns[0]).some((s) => s.includes(sys)),
        replay: strings(turns[1]).some((s) => s.includes(sys)),
        user: strings(turns[1]).some((s) => s.includes(user)),
        result: strings(turns[1]).some((s) => s.includes('QA-RESULT')),
        stateless: turns.every((t) => t.store === false),
      };
      return [
        ok(r, reply) &&
          turns.length === 2 &&
          calls === 1 &&
          notes.initial &&
          notes.replay &&
          notes.user &&
          notes.result &&
          notes.stateless,
        notes,
      ];
    },
  );
}

for (const [p, field, query] of [
  ['anthropic', 'last_id', 'after_id'],
  ['gemini', 'nextPageToken', 'pageToken'],
  ['cohere', 'next_page_token', 'page_token'],
]) {
  const batch = (n, cursor) => ({
    json: {
      ...(p === 'anthropic' ? { data: [{ id: 'm' + n }], has_more: !!cursor } : { models: [{ name: 'm' + n }] }),
      [field]: cursor,
    },
  });
  await check(
    'pages',
    p,
    discovery(p),
    '',
    (_, i) => batch(i, i === 1 ? 'second' : undefined),
    (r) =>
      r.code === 0 &&
      seen.length === 2 &&
      seen[1].url.searchParams.get(query) === 'second' &&
      listing(r)
        .map((x) => x.id)
        .join(',') === 'm1,m2',
  );
  await check(
    'pages',
    p + '-repeated',
    discovery(p),
    '',
    (_, i) => batch(i, 'same'),
    (r) => [
      seen.length === 2 && listing(r).length === 2 && JSON.stringify(r.x).includes('truncat'),
      { returned: listing(r).length },
    ],
  );
}
await check(
  'pages',
  'cap-pages',
  discovery('gemini'),
  '',
  (_, i) => ({ json: { models: [{ name: 'm' + i }], nextPageToken: 'next' + i } }),
  (r) => r.code === 0 && seen.length === 10 && listing(r).length === 10 && JSON.stringify(r.x).includes('truncat'),
);
await check(
  'pages',
  'cap-count',
  discovery('openai-chat'),
  '',
  { json: { data: Array.from({ length: 10003 }, (_, n) => ({ id: 'm' + n })) } },
  (r) => [listing(r).length === 10000 && JSON.stringify(r.x).includes('truncat'), { returned: listing(r).length }],
);
await check(
  'pages',
  'cap-16MiB',
  discovery('openai-chat'),
  '',
  { json: { data: [], padding: 'x'.repeat(16777216) } },
  (r) => r.code !== 0 && seen.length === 1,
);
await check(
  'pages',
  'metadata',
  discovery('openai-chat'),
  '',
  {
    json: {
      data: [
        { id: '', name: 'skip' },
        { id: key },
        { id: 'valid', name: key, context_length: 32768, top_provider: { max_completion_tokens: 2048 } },
      ],
    },
  },
  (r) => [
    r.code === 0 &&
      listing(r).length === 1 &&
      listing(r)[0].id === 'valid' &&
      JSON.stringify(r.x).includes('32768') &&
      JSON.stringify(r.x).includes('2048'),
    { returned: listing(r).length },
  ],
);
const sync = ['models', 'sync', '--json'],
  status = ['models', 'status', '--json'];
const spec = 'router/org/model',
  inspect = ['models', 'inspect', spec, '--offline', '--json'];
function mirror(context, n = 0) {
  const models = { 'org/model': { limit: { context, output: 512 }, tool_call: true, structured_output: false } };
  for (let i = 0; i < n; i++)
    models['org/bulk-' + i] = { limit: { context: 8192, output: 1024 }, name: 'Local ' + i };
  return {
    headers: { etag: '"v' + context + '"' },
    json: {
      router: { api: base, npm: '@ai-sdk/openai-compatible', models },
      unknown: {
        api: 'https://{account}.example/v1',
        npm: '@ai-sdk/openai',
        models: { unlisted: { limit: { output: 0 } } },
      },
    },
  };
}
await check('registry', 'cold-offline', inspect, '', normal, reject);
const first = await check(
  'registry',
  'sync',
  sync,
  '',
  mirror(8192),
  (r, b, a) =>
    r.code === 0 &&
    r.x.outcome === 'applied' &&
    r.x.current.variants === 2 &&
    a.path === '/api.json' &&
    !a.headers.authorization,
);
await check(
  'registry',
  'etag',
  sync,
  '',
  { status: 304, raw: '' },
  (r, b, a) => r.code === 0 && r.x.outcome === 'unchanged' && a.headers?.['if-none-match'] === '"v8192"',
);
await check('registry', 'invalid-import', sync, '', { raw: '{' }, (r) => r.code !== 0 && r.x?.ok === false);
await check(
  'registry',
  'unchanged',
  status,
  '',
  normal,
  (r) => success(r) && r.x.current.id === first.x.current.id && r.x.rejected.reason === 'invalid registry JSON',
);
await check('registry', 'inspect', inspect, '', normal, (r) => success(r) && JSON.stringify(r.x).includes(spec));
const importModel = ['endpoints', 'add', 'catalog', '--from', spec, '--key-env', 'QA_KEY', '--offline'];
await check('registry', 'consent', importModel, '', normal, reject);
await check(
  'registry',
  'template',
  ['endpoints', 'add', 'invalid', '--from', 'unknown/unlisted', '--offline', '--use-catalog-url'],
  '',
  normal,
  reject,
);
await check(
  'registry',
  'profile',
  [...importModel, '--use-catalog-url'],
  '',
  normal,
  (r) => success(r) && r.x.max_output === 512 && r.x.context_window === 8192,
);
const schemaReply = {
  json: {
    choices: [
      {
        index: 0,
        message: {
          role: 'assistant',
          content: null,
          tool_calls: [
            { id: 'one', type: 'function', function: { name: 'mukade_structured_response', arguments: fruit } },
          ],
        },
        finish_reason: 'tool_calls',
      },
    ],
  },
};
const auto = saved('catalog', '--schema', schema);
await check(
  'registry',
  'auto-tool',
  auto,
  user,
  schemaReply,
  (r, b) => ok(r, fruit) && b.model === 'org/model' && b.max_tokens === 512 && r.x.structured_via === 'tool',
);
await check(
  'registry',
  'override-model',
  [...auto, '--model', 'different'],
  user,
  { json: chat(fruit) },
  (r, b) => ok(r, fruit) && b.model === 'different' && r.x.structured_via === 'strict',
);
const dbBefore = fs.readFileSync(db);
await check(
  'registry',
  'bulk-5000',
  sync,
  '',
  mirror(4096, 5000),
  (r) => r.code === 0 && r.x.current.variants === 5002,
);
await check(
  'registry',
  'search',
  ['models', 'search', 'bulk-4999', '--provider', 'router', '--offline', '--json'],
  '',
  normal,
  (r) => success(r) && r.x.models.length === 1 && r.x.models[0].spec === 'router/org/bulk-4999',
);
await check(
  'registry',
  'drift',
  status,
  '',
  normal,
  (r) => success(r) && r.x.differences.some((d) => d.catalog_context === 4096),
);
await check(
  'registry',
  'rollback',
  [...sync, '--previous'],
  '',
  normal,
  (r) => success(r) && r.x.current.id === first.x.current.id && dbBefore.equals(fs.readFileSync(db)),
);
if (arg.catalog) {
  const raw = fs.readFileSync(arg.catalog);
  doc.catalog = { bytes: raw.length, sha256: createHash('sha256').update(raw).digest('hex') };
  const real = await check(
    'catalog',
    'public-snapshot',
    sync,
    '',
    { raw },
    (r) => r.code === 0 && r.x.current.variants > 0 && r.x.current.sha256 === doc.catalog.sha256,
  );
  const x = real.x?.current;
  doc.catalog.variants = x?.variants;
  doc.catalog.providers = x?.providers;
  if (x)
    for (const id of ['openai', 'anthropic', 'google', 'openrouter', 'deepseek']) {
      const models = JSON.parse(raw)[id]?.models;
      if (!models) continue;
      const variant = Object.keys(models).sort()[0];
      await check(
        'catalog',
        'inspect-' + id,
        ['models', 'inspect', id + '/' + variant, '--json', '--offline'],
        '',
        normal,
        (r) => success(r) && JSON.stringify(r.x).includes(id + '/' + variant),
      );
    }
}
const vault = add('sealed', '--protocol', 'openai-chat', '--base-url', base, '--model', 'test-model', '--vault');
await check(
  'vault',
  'save',
  [...vault, '--key-stdin'],
  key + '\n',
  normal,
  (r) =>
    success(r) &&
    !fs.readFileSync(path.join(data, 'endpoints.vault')).includes(key) &&
    !fs.readFileSync(db).includes(key),
);
await check('vault', 'use', saved('sealed'), user, normal, (r, b, a) => one(r) && auth('openai-chat', a.headers), {
  QA_KEY: '',
});
await check('vault', 'wrong-passphrase', saved('sealed'), user, normal, reject, {
  MUKADE_VAULT_PASSPHRASE: randomUUID(),
});
await check('vault', 'replace', [...vault, '--replace'], '', normal, success);
await check(
  'vault',
  'retained',
  saved('sealed'),
  user,
  normal,
  (r, b, a) => one(r) && auth('openai-chat', a.headers),
  { QA_KEY: '' },
);
await check(
  'vault',
  'remove',
  ['endpoints', 'remove', 'sealed'],
  '',
  normal,
  (r) => success(r) && !fs.existsSync(path.join(data, 'endpoints.vault')),
);
doc.bursts = [];
for (const [workers, count] of [
  [1, 12],
  [4, 32],
  [8, 48],
]) {
  seen = [];
  let next = 0;
  script = (a, n) => ({ json: chat(a.body.messages.at(-1).content), delay: (n % 4) * 4 });
  const t = performance.now(),
    times = [];
  await Promise.all(
    Array.from({ length: workers }, async () => {
      while (next < count) {
        const i = next++,
          msg = 'QA-' + workers + '-' + i + ':' + user.repeat(i % 2 ? 512 : 1);
        const r = await run(ask(), msg);
        times.push(r.ms);
        record(
          'burst',
          workers + '-' + i,
          r,
          ok(r, msg) && seen.filter((a) => a.body.messages.at(-1).content === msg).length === 1,
          { bytes: Buffer.byteLength(msg) },
        );
      }
    }),
  );
  const ms = Math.round(performance.now() - t);
  times.sort((a, b) => a - b);
  doc.bursts.push({
    workers,
    count,
    hits: seen.length,
    ms,
    rps: Number(((1000 * count) / ms).toFixed(2)),
    p50: times[Math.ceil(count * 0.5) - 1],
    p95: times[Math.ceil(count * 0.95) - 1],
    max: times.at(-1),
  });
  save();
}
server.close();
doc.ended = new Date().toISOString();
doc.passed = doc.rows.filter((r) => r.ok).length;
doc.limits = doc.rows.filter((r) => !r.ok && r.limitation).length;
doc.failed = doc.rows.length - doc.passed - doc.limits;
save();
console.log(JSON.stringify({ passed: doc.passed, limits: doc.limits, failed: doc.failed, bursts: doc.bursts }));
if (doc.failed) process.exitCode = 1;
