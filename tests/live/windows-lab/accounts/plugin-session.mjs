// The Windows CLI is real. Only a loopback server can answer the model prompt.
import fs from 'node:fs';
import { tools, hookCount, hasTool, markerValue } from './plugin-tools.mjs';
import path from 'node:path';
import { Worker } from 'node:worker_threads';
import { once } from 'node:events';
import { spawnSync } from 'node:child_process';
import { root, work, env, write } from './profiles.mjs';
import {
  id,
  bin,
  target,
  profile,
  alpha,
  beta,
  source,
  assert,
  step,
  verdict,
  edit,
  save,
  call,
  check,
  apply,
  inventory,
  installed,
  finish,
} from './plugin-lab.mjs';

const log = path.join(root, 'model.jsonl');
const mock = ['./mock-model.mjs', '../../mock-model.mjs']
  .map((p) => new URL(p, import.meta.url))
  .find((url) => fs.existsSync(url));
if (!mock) throw Error('Missing tests/live/mock-model.mjs');
const worker = new Worker(
  `const {parentPort,workerData:d}=require('node:worker_threads');
import(d.file).then(m=>m.startMock(d.log)).then(s=>parentPort.postMessage(s.url))`,
  { eval: true, workerData: { file: mock.href, log }, env },
);
const [url] = await once(worker, 'message');
assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(url), 'Unexpected model address');
const token = 'qa-local-only',
  model = 'mock-model',
  prompt = 'QAcheck';
function setup() {
  const put = (name, data) => write(path.join(profile, name), data);
  Object.assign(env, { MOCK_API_KEY: token, NO_PROXY: '127.0.0.1,localhost', API_RETRY_MAX: '0' });
  if (id === 'pi') {
    put('models.json', {
      providers: {
        mock: { baseUrl: url, api: 'anthropic-messages', apiKey: token, models: [{ id: model, input: ['text'] }] },
      },
    });
    put('settings.json', { defaultProvider: 'mock', defaultModel: model, quietStartup: true });
    return ['-p', prompt];
  }
  if (id === 'opencode') {
    put('opencode.json', {
      model: 'mock/' + model,
      autoupdate: false,
      share: 'disabled',
      provider: {
        mock: {
          npm: '@ai-sdk/openai-compatible',
          name: 'mock',
          options: { baseURL: url + '/v1', apiKey: token },
          models: { [model]: { name: model } },
        },
      },
    });
    return ['run', prompt];
  }
  if (id === 'codex') {
    put(
      'config.toml',
      'model = "mock-model"\nmodel_provider = "mock"\nsandbox_mode = "read-only"\nmodel_providers.mock = { name = "mock", base_url = "' +
        url +
        '/v1", wire_api = "responses", env_key = "MOCK_API_KEY", request_max_retries = 0, stream_max_retries = 0 }\n',
    );
    return ['exec', '--skip-git-repo-check', prompt];
  }
  if (id === 'claude_code') {
    Object.assign(env, {
      ENABLE_TOOL_SEARCH: 'false',
      ANTHROPIC_BASE_URL: url,
      ANTHROPIC_API_KEY: token,
      CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS: '1',
    });
    return ['-p', prompt];
  }
  if (id === 'hermes')
    return [
      'chat',
      '-Q',
      '--provider',
      'custom',
      '--base-url',
      url + '/v1',
      '--api-key',
      token,
      '-m',
      model,
      '-q',
      prompt,
    ];
  throw Error('No safe loopback configuration for this fixture');
}
function send(args, expected, match = prompt) {
  const offset = fs.existsSync(log) ? fs.statSync(log).size : 0;
  const cmd = bin.endsWith('.cmd');
  const cli = [bin, ...args];
  assert(
    cli.every((s) => !/["%&^!<>|\r\n]/.test(s)),
    'Unsafe shell path',
  );
  const p = spawnSync(
    cmd ? process.env.ComSpec : bin,
    cmd ? ['/d', '/s', '/c', '"' + cli.map((s) => '"' + s + '"').join(' ') + '"'] : args,
    {
      env,
      cwd: work,
      encoding: 'utf8',
      timeout: 65000,
      windowsHide: true,
      windowsVerbatimArguments: cmd,
      maxBuffer: 1600000,
    },
  );
  const requests = fs.existsSync(log)
    ? fs
        .readFileSync(log)
        .subarray(offset)
        .toString('utf8')
        .trim()
        .split('\n')
        .filter(Boolean)
        .map((s) => JSON.parse(s))
        .filter(
          (r) =>
            r.method === 'POST' &&
            /\/(messages|responses|chat\/completions)$/.test(r.path) &&
            JSON.stringify(r.body).includes(match),
        )
    : [];
  if (p.status !== 0 || !requests.length || !p.stdout.includes('MOCK-REPLY')) {
    write(
      path.join(root, 'session-error.txt'),
      (p.error?.code || '') + ' ' + p.status + ' ' + p.stderr.slice(-800),
    );
    throw Error(
      'Expected local reply. Exit ' + (p.error?.code || p.status) + ', matching POSTs ' + requests.length,
    );
  }
  if (!expected) return requests;
  const content = JSON.stringify(requests.map((r) => r.body)).replaceAll('\\\\', '/');
  for (const name of [alpha, beta]) {
    const found = ['1.0.0', '2.0.0'].filter(
      (v) =>
        content.includes('Check ' + name + ' version ' + v) ||
        content.includes('/' + name + '/' + v + '/skills/' + name) ||
        content.includes('QA-' + name + '-' + v) ||
        content.includes('QA version ' + v + ' ' + name),
    );
    assert(
      found.join() === (expected[name] || ''),
      name + ' version in request: ' + (found.join() || 'absent') + ' expected ' + (expected[name] || 'absent'),
    );
    if (!expected[name]) assert(!content.includes(name), name + ' still in request');
  }
  return requests;
}
function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  const args = setup();
  edit('save_target', { target });
  assert(!inventory().length, 'Nonempty profile');
  for (const name of [alpha, beta]) {
    source(name, '1.0.0');
    save(name);
  }
  tools();
  apply(check(), ['install']);
  installed(alpha, '1.0.0');
  installed(beta, '1.0.0');
  const pair = { [alpha]: '1.0.0', [beta]: '1.0.0' };
  let initial;
  step('session.pair', () => {
    initial = send(args, pair);
  });
  if (['claude_code', 'codex'].includes(id))
    step('session.mcp', () => assert(initial && hasTool(initial), 'Tool absent from request.tools'));
  if (id === 'claude_code') {
    step('session.hook', () => assert(hookCount() === 1, 'Expected one hook, found ' + hookCount()));
    step('session.command', () => {
      send(['-p', '/qa-alfa:probe'], null, markerValue);
    });
  }

  source(alpha, '2.0.0');
  apply(check(), ['update']);
  installed(alpha, '2.0.0');
  step('session.update', () => send(args, { ...pair, [alpha]: '2.0.0' }));
  if (['codex', 'claude_code'].includes(id)) {
    const key = installed(alpha, '2.0.0').id;
    const toggle = (on) => {
      if (id === 'claude_code') {
        const exe = path.resolve(bin, '../../@anthropic-ai/claude-code/bin/claude.exe');
        const result = spawnSync(exe, ['plugin', on ? 'enable' : 'disable', key, '--scope', 'user'], {
          cwd: work,
          env,
          timeout: 30000,
          windowsHide: true,
        });
        assert(result.status === 0, 'Native toggle failed');
      } else {
        const p = path.join(profile, 'config.toml'),
          s = fs.readFileSync(p, 'utf8');
        const g = s.split(/(?=^\[)/m).find((x) => x.startsWith('[plugins.') && x.split('\n')[0].includes(key));
        assert(g, 'Missing config');
        write(p, s.replace(g, g.replace(/enabled\s*=\s*(true|false)/, 'enabled = ' + on)));
      }
      assert(installed(alpha, '2.0.0').enabled === on, 'Mismatch after toggle');
    };
    step('session.disable', () => {
      toggle(false);
      send(args, { [beta]: '1.0.0' });
    });
    step('session.enable', () => {
      toggle(true);
      send(args, { ...pair, [alpha]: '2.0.0' });
    });
  }
  for (const name of [alpha, beta]) save(name, []);
  edit('set_removal_policy', { mode: 'remove' });
  apply(check(), ['remove'], { confirm_removals: 2 });
  assert(!inventory().length, 'Copies left');
  const count = hookCount();
  step('session.remove', () => {
    const last = send(args, {});
    assert(!hasTool(last) && hookCount() === count, 'Tool or hook survived removal');
  });
}
try {
  run();
} catch (e) {
  verdict('runner', 'FAIL', e.message);
} finally {
  await worker.terminate();
  finish();
}
