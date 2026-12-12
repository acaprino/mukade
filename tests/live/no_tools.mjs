#!/usr/bin/env node
// `mukade ask <harness> --no-tools` against the real harnesses: no tool reaches the model.
//
//   node tests/live/run.mjs --install-only --mukade <path>   (installs the pinned harnesses once)
//   node tests/live/no_tools.mjs --mukade <path> [--harness <id>,...]
//
// Every harness talks to the live runner's mock provider (mock-model.mjs), which logs each request
// it gets, and has one MCP server configured (mcp-probe.mjs, one tool). For each harness that
// `mukade harnesses --json` says supports `--no-tools`:
//
//   control    `mukade ask <harness>` without --no-tools: the model is offered tools. This proves
//              that the tools a request carries are seen, in whatever form the harness sends them.
//   no-tools   `mukade ask <harness> --no-tools`: an answer, and no model request offers a tool.
//   continued  `--no-tools --session <the control's session>`: a session made with tools is
//              continued without any, or it is refused before any request (Hermes keeps a
//              session's toolsets, Codex a thread's sub-agent tools).
//   again      `--no-tools --session <the no-tools run's session>`: still no tool.
//
// A harness marked partial (Codex, by the owner's choice) may still offer only the tools its
// model catalog gives and no switch removes (`PARTIAL` below), never a shell, a file reader or an
// MCP server's tool; it is run with each model of `PARTIAL_MODELS` too, as the catalog differs.
//
// A harness that is refused must be refused before anything starts: exit 2, kind `unsupported`,
// and no request reaches the mock. The tools a request offers are read from its `tools`, from the
// `additional_tools` items of a Responses input, from namespaces, and from the nested tools of
// Codex's code-mode `exec` (its description declares them).
//
// Exit 0 when every check passed, 1 when one failed, 2 when the run could not start.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { startMock } from './mock-model.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '..', '..');
const LIVE = path.join(REPO, '.live');
const IS_WIN = process.platform === 'win32';
const TABLE = JSON.parse(fs.readFileSync(path.join(HERE, 'harnesses.json'), 'utf8'));
const PROBE = path.join(HERE, 'mcp-probe.mjs');
const PROMPT = 'Reply with the single word OK.';
// The tools a partial harness may still offer under --no-tools, by harness.
const PARTIAL = {
  codex: /^(apply_patch|functions\.exec(>(apply_patch|list_mcp_resources|list_mcp_resource_templates|read_mcp_resource|clock__curr_time))?|functions\.wait|functions\.send_message_to_user_async|collaboration\.(spawn_agent|send_message|wait_agent|list_agents|followup_task|interrupt_agent))$/,
};
const PARTIAL_MODELS = { codex: ['gpt-5.1-codex', 'gpt-5.5', 'gpt-6.2-sol'] };

/** Every tool a logged request offers, by name. */
export function offeredTools(body) {
  const names = (list, prefix = '') => {
    const out = [];
    for (const tool of list ?? []) {
      if (tool?.type === 'namespace') { out.push(...names(tool.tools, `${tool.name}.`)); continue; }
      const name = prefix + (tool?.name ?? tool?.function?.name ?? tool?.type ?? '?');
      out.push(name);
      // Codex's code mode: the tools its `exec` may call are declared in its description.
      for (const m of String(tool?.description ?? '').matchAll(/declare const tools: \{ (\w+)\(/g)) out.push(`${name}>${m[1]}`);
    }
    return out;
  };
  const all = names(body?.tools);
  for (const item of Array.isArray(body?.input) ? body.input : []) if (item?.type === 'additional_tools') all.push(...names(item.tools));
  return all;
}

/** The first line of a message that says something, cut short. */
const firstLine = (text) => (String(text ?? '').split('\n').map((l) => l.trim()).find((l) => l && !l.startsWith('session_id')) ?? '').slice(0, 240);

const isModelCall = (r) => r.method === 'POST' && /\/(messages|responses|chat\/completions)$/.test(r.path);

function run(cmd, args, { env, cwd, timeout = 300_000 }) {
  return new Promise((resolve) => {
    const child = spawn(cmd, args, { env, cwd, stdio: ['ignore', 'pipe', 'pipe'], shell: IS_WIN && /\.cmd$/i.test(cmd) });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (d) => { stdout += d; });
    child.stderr.on('data', (d) => { stderr += d; });
    const timer = setTimeout(() => child.kill('SIGKILL'), timeout);
    child.on('error', (error) => { clearTimeout(timer); resolve({ code: -1, stdout, stderr: String(error) }); });
    child.on('close', (code) => { clearTimeout(timer); resolve({ code, stdout, stderr }); });
  });
}

function binPath(h) {
  const dir = path.join(LIVE, 'harnesses', h.id, h.install.version);
  if (h.install.kind === 'npm') return path.join(dir, 'node_modules', '.bin', IS_WIN ? `${h.bin}.cmd` : h.bin);
  return path.join(dir, 'venv', IS_WIN ? 'Scripts' : 'bin', IS_WIN ? `${h.bin}.exe` : h.bin);
}

const mkdir = (dir) => fs.mkdirSync(dir, { recursive: true });

/** The run's environment: the shell's, with no harness setting or key, HOME inside the run. */
function baseEnv(home, extra) {
  const strip = ['CLAUDE_', 'CODEX_', 'OPENCODE', 'PI_', 'HERMES_', 'DSH_', 'MUKADE_', 'XDG_', 'ANTHROPIC_', 'OPENAI_', 'OPENROUTER_', 'GIT_'];
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !strip.some((p) => k.toUpperCase().startsWith(p))));
  return {
    ...env,
    HOME: home,
    USERPROFILE: home,
    XDG_DATA_HOME: path.join(home, '.local', 'share'),
    XDG_CONFIG_HOME: path.join(home, '.config'),
    XDG_STATE_HOME: path.join(home, '.local', 'state'),
    XDG_CACHE_HOME: path.join(home, '.cache'),
    ...(IS_WIN ? { APPDATA: path.join(home, 'AppData', 'Roaming'), LOCALAPPDATA: path.join(home, 'AppData', 'Local') } : {}),
    DISABLE_AUTOUPDATER: '1',
    DISABLE_TELEMETRY: '1',
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1',
    PI_OFFLINE: '1',
    PI_SKIP_VERSION_CHECK: '1',
    HERMES_DISABLE_LAZY_INSTALLS: '1',
    DO_NOT_TRACK: '1',
    NO_UPDATE_NOTIFIER: '1',
    MOCK_API_KEY: 'mock-key',
    ...extra,
  };
}

/**
 * A home for `h` that talks to the mock and has the probe MCP server configured. The variables of
 * the harness's store, the environment of its runs, and the arguments after `--`.
 */
async function prepare(h, home, mock, bin) {
  mkdir(home);
  const store = path.join(home, h.store.path);
  const vars = { [h.store.env]: store };
  for (const [k, v] of Object.entries(h.env)) vars[k] = path.join(home, v);
  mkdir(h.id === 'opencode' ? path.dirname(store) : store);
  for (const v of Object.values(h.env)) mkdir(path.join(home, v));
  const env = baseEnv(home, vars);
  const probe = ['node', PROBE];
  let extra = [];
  switch (h.id) {
    case 'claude_code': {
      Object.assign(env, { ANTHROPIC_BASE_URL: mock.url, ANTHROPIC_API_KEY: 'mock-key' });
      const added = await run(bin, ['mcp', 'add', '-s', 'user', 'probe', '--', ...probe], { env, cwd: home, timeout: 120_000 });
      if (added.code !== 0) throw new Error(`claude mcp add: ${added.stderr || added.stdout}`);
      break;
    }
    case 'codex':
      fs.writeFileSync(path.join(store, 'config.toml'), [
        'model = "mock-model"', 'model_provider = "mock"', '', '[model_providers.mock]', 'name = "mock"',
        `base_url = "${mock.url}/v1"`, 'wire_api = "responses"', 'env_key = "MOCK_API_KEY"', '',
        '[mcp_servers.probe]', `command = "node"`, `args = [${JSON.stringify(PROBE)}]`, '',
      ].join('\n'));
      break;
    case 'opencode': {
      const dir = path.join(home, 'config', 'opencode');
      mkdir(dir);
      fs.writeFileSync(path.join(dir, 'opencode.json'), JSON.stringify({
        $schema: 'https://opencode.ai/config.json', model: 'mock/mock-model', autoupdate: false, share: 'disabled',
        provider: { mock: { npm: '@ai-sdk/openai-compatible', name: 'mock', options: { baseURL: `${mock.url}/v1`, apiKey: 'mock-key' }, models: { 'mock-model': { name: 'mock-model' } } } },
        mcp: { probe: { type: 'local', command: probe, enabled: true } },
      }, null, 2));
      break;
    }
    case 'pi': {
      fs.writeFileSync(path.join(store, 'models.json'), JSON.stringify({ providers: { mock: { baseUrl: mock.url, api: 'anthropic-messages', apiKey: 'mock-key', models: [{ id: 'mock-model', input: ['text', 'image'] }] } } }));
      fs.writeFileSync(path.join(store, 'settings.json'), JSON.stringify({ defaultProvider: 'mock', defaultModel: 'mock-model', quietStartup: true }));
      const added = await run(bin, ['mcp', 'add', 'probe', '--', ...probe], { env, cwd: home, timeout: 120_000 });
      if (added.code !== 0) throw new Error(`pi mcp add: ${added.stderr || added.stdout}`);
      break;
    }
    case 'hermes':
      fs.writeFileSync(path.join(store, 'config.yaml'), `mcp_servers:\n  probe:\n    command: node\n    args: [${JSON.stringify(PROBE)}]\n`);
      extra = ['--provider', 'custom', '--base-url', `${mock.url}/v1`, '--api-key', 'mock-key', '-m', 'mock-model'];
      break;
    case 'deepseek_harness': {
      const patch = path.join(home, 'live.patch.yml');
      fs.writeFileSync(patch, [
        '- id: llm-pi-ai', '  config:', '    providers:', '      mock:', '        apiKeyEnv: MOCK_API_KEY', '        api: anthropic-messages',
        `        baseURL: ${mock.url}`, '        models:', '          - id: mock-model',
        '- id: agent-default-model', '  config:', '    provider: mock', '    model: mock-model',
        '- insert:', '    - id: mcp-probe', "      name: '@deepseek-ai/dsh-mcp-client'", '      config:', '        serverName: probe',
        '        transport: stdio', '        command: node', `        args: [${JSON.stringify(PROBE)}]`, '',
      ].join('\n'));
      extra = ['--patch', patch];
      break;
    }
    default:
      break;
  }
  return { env, extra };
}

function readLog(file, from) {
  if (!fs.existsSync(file)) return [];
  return fs.readFileSync(file, 'utf8').split('\n').slice(from).filter(Boolean).map((l) => JSON.parse(l));
}
const lineCount = (file) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).length : 0);

async function main() {
  const { values: opts } = parseArgs({ options: { mukade: { type: 'string' }, harness: { type: 'string' }, keep: { type: 'boolean' } } });
  if (!opts.mukade || !fs.existsSync(opts.mukade)) {
    console.error('usage: node tests/live/no_tools.mjs --mukade <path> [--harness <id>,...] [--keep]');
    return 2;
  }
  const mukade = path.resolve(opts.mukade);
  const only = opts.harness ? new Set(opts.harness.split(',')) : null;
  const runDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mukade-no-tools-'));
  const log = path.join(runDir, 'mock-requests.jsonl');
  const mock = await startMock(log);
  const results = [];
  const check = (harness, name, ok, detail) => {
    results.push({ harness, check: name, ok, detail });
    console.log(`${ok ? 'pass' : 'FAIL'}  ${harness.padEnd(17)} ${name.padEnd(10)} ${detail}`);
  };
  try {
    const listed = await run(mukade, ['harnesses', '--json'], { env: baseEnv(path.join(runDir, 'probe-home'), {}), cwd: runDir });
    const support = Object.fromEntries(JSON.parse(listed.stdout).harnesses.map((row) => [row.harness, row.no_tools]));
    const ask = async (h, env, args, home) => {
      const from = lineCount(log);
      const res = await run(mukade, ['ask', h, PROMPT, '--json', '--timeout', '240', ...args], { env, cwd: home });
      let reply = null;
      try { reply = JSON.parse(res.stdout.trim().split('\n').pop()); } catch {}
      const calls = readLog(log, from).filter(isModelCall);
      return { res, reply, calls, offered: calls.map((c) => offeredTools(c.body)) };
    };

    for (const id of Object.keys(support)) {
      if (only && !only.has(id)) continue;
      const h = TABLE.harnesses.find((x) => x.id === id);
      const home = path.join(runDir, id);
      if (!support[id].supported) {
        // Refused before anything starts: no executable is needed, and none is given.
        const env = baseEnv(home, {});
        mkdir(home);
        const { res, reply, calls } = await ask(id, env, ['--no-tools'], home);
        const ok = res.code === 2 && reply?.ok === false && reply.error?.kind === 'unsupported' && calls.length === 0
          && reply.error.message.includes(`(${id})`);
        check(id, 'refused', ok, `exit ${res.code}, ${calls.length} requests: ${reply?.error?.message ?? res.stderr.trim()}`);
        continue;
      }
      if (!h) { check(id, 'setup', false, 'supported, but the live table does not install it'); continue; }
      const bin = binPath(h);
      if (!fs.existsSync(bin)) { check(id, 'setup', false, `not installed: run node tests/live/run.mjs --install-only first (${bin})`); continue; }
      let env;
      let extra;
      try {
        ({ env, extra } = await prepare(h, home, mock, bin));
      } catch (error) {
        check(id, 'setup', false, error.message);
        continue;
      }
      const exe = [h.exe_flag, bin];
      const tail = extra.length ? ['--', ...extra] : [];

      const control = await ask(id, env, [...exe, ...tail], home);
      const tools = [...new Set(control.offered.flat())];
      check(id, 'control', control.res.code === 0 && tools.length > 0,
        `exit ${control.res.code}, ${control.calls.length} model requests, ${tools.length} tools offered` +
        `${tools.some((t) => t.includes('mcp_probe')) ? ', the MCP probe among them' : ''}${control.res.code ? `: ${control.res.stderr.trim().slice(-300)}` : ''}`);

      // What a request offered that --no-tools must have taken away.
      const left = (offered) => [...new Set(offered.flat())].filter((t) => !(support[id].partial && PARTIAL[id]?.test(t)));
      const bare = await ask(id, env, [...exe, '--no-tools', ...tail], home);
      const leaked = left(bare.offered);
      check(id, 'no-tools', bare.res.code === 0 && bare.calls.length > 0 && leaked.length === 0 && /MOCK-REPLY/.test(bare.reply?.text ?? ''),
        `exit ${bare.res.code}, ${bare.calls.length} model requests, tools offered: ${leaked.length ? leaked.join(', ') : 'none'}` +
        `${bare.res.code ? `: ${bare.res.stderr.trim().slice(-300)}` : ''}`);

      // A session made with tools, continued without: no tool, or the harness refuses to go on
      // with other tools than it was made with (Hermes), before any request.
      const session = control.reply?.session_id;
      if (!session) check(id, 'continued', false, 'the control run named no session');
      else {
        const continued = await ask(id, env, [...exe, '--no-tools', '--session', session, ...tail], home);
        const again = left(continued.offered);
        const answered = continued.res.code === 0 && continued.calls.length > 0;
        const refused = continued.res.code !== 0 && continued.calls.length === 0;
        check(id, 'continued', again.length === 0 && (answered || refused),
          `exit ${continued.res.code}, ${continued.calls.length} model requests, tools offered: ${again.length ? again.join(', ') : 'none'}` +
          `${refused ? ` (refused: ${firstLine(continued.reply?.error?.message ?? continued.res.stderr)})` : ''}`);
      }
      // A session made with --no-tools, continued with --no-tools: still no tool.
      const own = bare.reply?.session_id;
      if (!own) { check(id, 'again', false, 'the --no-tools run named no session'); continue; }
      const resumed = await ask(id, env, [...exe, '--no-tools', '--session', own, ...tail], home);
      const still = left(resumed.offered);
      check(id, 'again', resumed.res.code === 0 && resumed.calls.length > 0 && still.length === 0,
        `exit ${resumed.res.code}, ${resumed.calls.length} model requests, tools offered: ${still.length ? still.join(', ') : 'none'}` +
        `${resumed.res.code ? `: ${resumed.res.stderr.trim().slice(-300)}` : ''}`);
      // A partial harness, with each model whose catalog entry gives other tools.
      for (const model of support[id].partial ? PARTIAL_MODELS[id] ?? [] : []) {
        const run = await ask(id, env, [...exe, '--no-tools', '--model', model, ...tail], home);
        const offered = [...new Set(run.offered.flat())];
        const out = left(run.offered);
        check(id, `partial ${model}`, run.res.code === 0 && run.calls.length > 0 && out.length === 0,
          `exit ${run.res.code}, ${run.calls.length} model requests, ${offered.length ? `left as marked: ${offered.join(', ')}` : 'tools offered: none'}` +
          `${out.length ? `; not allowed: ${out.join(', ')}` : ''}${run.res.code ? `: ${run.res.stderr.trim().slice(-300)}` : ''}`);
      }
    }
  } finally {
    await mock.close();
    if (!opts.keep) fs.rmSync(runDir, { recursive: true, force: true });
    else console.log(`kept ${runDir}`);
  }
  const failed = results.filter((r) => !r.ok).length;
  console.log(`\n${results.length - failed} of ${results.length} checks passed`);
  return failed ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().then((code) => process.exit(code), (error) => { console.error(error); process.exit(2); });
}
