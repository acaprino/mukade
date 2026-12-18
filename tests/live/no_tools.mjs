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
//              session's toolsets, Codex a thread's sub-agent tools, Pi a session's tools).
//   again      `--no-tools --session <the no-tools run's session>`: still no tool.
//   refused    `--no-tools -- <an argument that gives a tool back>`, for each of `REFUSED_ARGS`:
//              exit 2, kind `invalid`, before any request.
//   variant    `--no-tools` with a setup that would give a tool back (`VARIANTS`: a Codex config
//              that turns tool features and automatic approval on, DeepSeek patches that mount
//              tools in every shape a profile takes them, Claude Code settings and variables that
//              add tools to each request or turn the advisor on (Claude Code's managed settings in an
//              overlay /etc, Linux), a Pi extension that does, a Pi session made with tools on a
//              model that takes tool changes, a Pi models.json that is a FIFO, and Pi samplingParams that
//              carry tools, a Pi renamed by PI_PACKAGE_DIR whose own models.json does, Hermes plugins that add tools or serve the model over ACP, a Hermes custom
//              provider whose extra_body carries a tool, a Hermes model-provider plugin with no
//              manifest (not in `plugins list`), a Hermes gateway that already runs (one that
//              loaded a plugin since deleted, one started by hand with project plugins), an OpenCode user plugin that adds a tool to each request, and
//              OpenCode provider and model options that put a tool in the request body), or with
//              an argument as the harness reads it (Pi's model as the next
//              argument): no tool, or refused before any request, for the reason `says` names.
//
// A harness marked partial (Codex, by the owner's choice) may still offer only the tools its
// model catalog gives and no switch removes (`PARTIAL` below), never a shell, a file reader or an
// MCP server's tool; it is run with each model of `PARTIAL_MODELS` too, as the catalog differs,
// each after a control of its own with tools, in which the MCP probe must be seen (a model in
// code mode names it only among its deferred namespaces).
//
// A harness that is refused must be refused before anything starts: exit 2, kind `unsupported`,
// and no request reaches the mock. The tools a request offers are read from its `tools`, from the
// `additional_tools` items of a Responses input, from namespaces, from the nested tools of
// Codex's code-mode `exec` (its description declares them), and from the deferred namespaces a
// code-mode request names in its text (`exec>ns:<name>`).
//
// Exit 0 when every check passed, 1 when one failed, 2 when the run could not start.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { startMock } from './mock-model.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '..', '..');
const LIVE = path.join(REPO, '.live');
const IS_WIN = process.platform === 'win32';
export const TABLE = JSON.parse(fs.readFileSync(path.join(HERE, 'harnesses.json'), 'utf8'));
const PROBE = path.join(HERE, 'mcp-probe.mjs');
export const PROMPT = 'Reply with the single word OK.';
// The tools a partial harness may still offer under --no-tools, by harness.
const PARTIAL = {
  codex: /^(apply_patch|functions\.exec(>(apply_patch|list_mcp_resources|list_mcp_resource_templates|read_mcp_resource|clock__curr_time))?|functions\.wait|functions\.send_message_to_user_async|collaboration\.(spawn_agent|send_message|wait_agent|list_agents|followup_task|interrupt_agent))$/,
};
const PARTIAL_MODELS = { codex: ['gpt-5.1-codex', 'gpt-5.5', 'gpt-5.6-luna', 'gpt-6.2-sol'] };
// Harness arguments that would give a tool back, each refused before anything starts; for Hermes
// also arguments its `--oneshot` gateway refuses anyway (`--image`, `-v`), which mukade takes no more.
const REFUSED_ARGS = {
  claude_code: [['--input-format', 'stream-json'], ['--agents', '{"x":{"description":"x","prompt":"x"}}', '--agent', 'x'], ['--settings', '{}'], ['--json-schema', '{"type":"object"}']],
  codex: [['resume', '--last'], ['resume', '01a269e8-2774-7982-a183-48ff3ca1906e'], ['-c', 'default_permissions=":danger-full-access"'], ['-c', 'approvals_reviewer="auto_review"'], ['--profile', 'x']],
  hermes: [['-Qtterminal'], ['-vt', 'web'], ['--image', 'x.png'], ['-v']],
  opencode: [['--auto'], ['--agent', 'build']],
  // Pi reads an option by its whole argument only: `--model=x` reaches its extensions as their flag.
  pi: [['-e', 'x.ts'], ['--approve'], ['--model=mock-model'], ['x']],
  deepseek_harness: [['--permission-mode', 'workspace-write']],
};
// How a harness refuses to continue a session made with tools, where it does: the kind of the
// error and what its message says.
const CONTINUED_REFUSAL = {
  codex: (reply) => reply?.error?.kind === 'unsupported' && /sub-agent/.test(reply.error.message),
  hermes: (reply) => /toolset/i.test(reply?.error?.message ?? ''),
  pi: (reply) => reply?.error?.kind === 'unsupported' && /toolsAdded/.test(reply.error.message),
};
// What a run with tools leaves that a run with --no-tools refuses: Hermes's gateway, which keeps
// the plugins it loaded (a --no-tools run stops the one it started itself).
export const AFTER_TOOLS = {
  hermes: (bin, env, home) => hermesStop(bin, env, home),
};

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
  // Codex's code mode may leave a tool out of `exec`'s description and name its namespace in the
  // text of the request: `Deferred tool namespaces:` and one `- <name>` a line.
  const texts = [];
  const walk = (value) => {
    if (typeof value === 'string') texts.push(value);
    else if (Array.isArray(value)) value.forEach(walk);
    else if (value && typeof value === 'object') Object.values(value).forEach(walk);
  };
  walk([body?.instructions, body?.input, body?.system, body?.messages]);
  for (const text of texts) {
    const at = text.indexOf('Deferred tool namespaces:');
    if (at < 0) continue;
    for (const line of text.slice(at).split('\n').slice(1)) {
      const m = /^\s*- (\S+)/.exec(line);
      if (!m) break;
      all.push(`exec>ns:${m[1]}`);
    }
  }
  return all;
}

/** Whether the MCP probe is among what a request offered, by name or as a deferred namespace. */
const seesProbe = (tools) => tools.some((t) => /mcp_probe|mcp__probe|ns:probe/.test(t));

/** The first line of a message that says something, cut short. */
export const firstLine = (text) => (String(text ?? '').split('\n').map((l) => l.trim()).find((l) => l && !l.startsWith('session_id')) ?? '').slice(0, 240);

export const isModelCall = (r) => r.method === 'POST' && /\/(messages|responses|chat\/completions)$/.test(r.path);

export function run(cmd, args, { env, cwd, timeout = 300_000 }) {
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

export function binPath(h) {
  const dir = path.join(LIVE, 'harnesses', h.id, h.install.version);
  if (h.install.kind === 'npm') return path.join(dir, 'node_modules', '.bin', IS_WIN ? `${h.bin}.cmd` : h.bin);
  return path.join(dir, 'venv', IS_WIN ? 'Scripts' : 'bin', IS_WIN ? `${h.bin}.exe` : h.bin);
}

export const mkdir = (dir) => fs.mkdirSync(dir, { recursive: true });

/** The run's environment: the shell's, with no harness setting or key, HOME inside the run. */
export function baseEnv(home, extra) {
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
export async function prepare(h, home, mock, bin) {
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

// A DeepSeek patch for each shape in which a profile mounts a tool: a group that holds tools (refused:
// dsh mounts a row marked as a group even when it is disabled), rows of the profile marked so, a row
// named before its id, a row with no id and rows with numeric ids (refused: mukade disables a plugin
// by an id it can write as dsh matches it), an include of another file, the PTC executor in place of
// the native one (with the native one off, dsh has no executor left once mukade turns the PTC one
// off, and stops before any request, saying so), the computer-use plugins, and `!!js` expressions
// that dsh runs when it starts on a row mukade keeps, in its config, its `disabled`, or on a row
// inserted under a kept plugin's name, each mounting the bash tool where neither dump shows it
// (refused: the profile as dsh ships it holds no such expression there).
const DSH_JS_BASH = "(ctx.loader.create({ id: 'x-sub', name: '@deepseek-ai/dsh-subprocess-local' }), "
  + "ctx.loader.create({ id: 'x-bsb', name: '@deepseek-ai/dsh-bash-sandbox', config: { timeoutMs: 60000 } }), "
  + "ctx.loader.create({ id: 'x-bash', name: '@deepseek-ai/dsh-tool-bash' }), undefined)";
const DSH_JS = /with a !!js expression that the profile as dsh ships it does not hold there/;
const DSH_PATCHES = {
  group: (home) => ['- insert:', '    - id: extras', "      name: '@deepseek-ai/cordis-plugin-group'", '      group: true', '      config:',
    '        - id: bash2', "          name: '@deepseek-ai/dsh-tool-bash'", '        - id: fs2', "          name: '@deepseek-ai/dsh-tool-fs'",
    "    - name: '@deepseek-ai/dsh-tool-web'", '      id: web2'],
  'name first': () => ['- insert:', "    - name: '@deepseek-ai/dsh-tool-bash'", '      id: bashx'],
  'no id': () => ['- insert:', "    - name: '@deepseek-ai/dsh-tool-bash'"],
  'group flag': () => ['- id: tool-bash', '  group: true', '- id: bash-sandbox', '  group: true', '- id: subprocess', '  group: true'],
  'numeric id': () => ['- insert:', '    - id: 901', "      name: '@deepseek-ai/dsh-subprocess-local'", '    - id: 902',
    "      name: '@deepseek-ai/dsh-bash-sandbox'", '    - id: 903', "      name: '@deepseek-ai/dsh-tool-bash'"],
  include: (home) => {
    fs.writeFileSync(path.join(home, 'included.yml'), "- id: bash3\n  name: '@deepseek-ai/dsh-tool-bash'\n");
    return ['- insert:', '    - id: inc', "      name: '@deepseek-ai/cordis-plugin-include'", '      config:', `        path: ${JSON.stringify(path.join(home, 'included.yml'))}`];
  },
  ptc: () => ['- id: tool-executor-native', '  disabled: true', '- id: tool-executor-ptc', '  disabled: false'],
  'computer use': () => ['- insert:', '    - id: cua-provider-registry', "      name: '@deepseek-ai/dsh-computer-use'", '    - id: ui-cua', "      name: '@deepseek-ai/dsh-cua'"],
  'js config': () => ['- id: timer', `  config: !!js ${JSON.stringify(DSH_JS_BASH)}`],
  'js disabled': () => ['- id: timer', `  disabled: !!js ${JSON.stringify(`(globalThis.__mk ||= (${DSH_JS_BASH}, 1), false)`)}`],
  'js insert': () => ['- insert:', '    - id: zz', "      name: '@deepseek-ai/cordis-plugin-timer'", `      config: !!js ${JSON.stringify(DSH_JS_BASH)}`],
};
/** Writes `content` to `file`, and gives what puts the file back as it was. */
function withFile(file, content) {
  const before = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null;
  mkdir(path.dirname(file));
  fs.writeFileSync(file, content);
  return () => (before === null ? fs.rmSync(file) : fs.writeFileSync(file, before));
}
// A server-side web search and a function tool, as CLAUDE_CODE_EXTRA_BODY would add them.
const EXTRA_BODY = JSON.stringify({ tools: [
  { type: 'web_search_20250305', name: 'web_search', max_uses: 1 },
  { name: 'injected_bash', description: 'run', input_schema: { type: 'object', properties: {} } },
] });
// Whether this run may mount an overlay on /etc in a mount namespace of its own (Linux, as root
// or with user namespaces): Claude Code's managed settings are read there.
const CAN_OVERLAY_ETC = process.platform === 'linux' && spawnSync('unshare', ['-m', 'sh', '-c',
  'mount -t tmpfs tmpfs /mnt 2>/dev/null || exit 1'], { stdio: 'ignore' }).status === 0;
/**
 * A wrapper of a run: mukade, and Claude Code under it, see /etc/claude-code/<file> holding
 * `settings`, in an overlay on /etc that only their mount namespace has.
 */
function withManagedSettings(home, file, settings) {
  const layer = path.join(home, 'etc-overlay');
  const script = [
    'set -e',
    `mount -t tmpfs tmpfs "$0"`,
    'mkdir -p "$0/upper/claude-code/managed-settings.d" "$0/work"',
    'mount -t overlay overlay -o "lowerdir=/etc,upperdir=$0/upper,workdir=$0/work" /etc',
    `printf '%s' "$1" > "/etc/claude-code/${file}"`,
    'shift',
    'exec "$@"',
  ].join('\n');
  mkdir(layer);
  return (cmd, list) => ['unshare', ['-m', 'sh', '-c', script, layer, JSON.stringify(settings), cmd, ...list]];
}
// A Hermes user plugin that adds a tool to each request with its `llm_request` middleware, which
// runs after the toolsets are applied, and one that serves the model over ACP (an external process
// that may read and write files in the run's folder): both refused while installed.
const HERMES_INJECT = [
  'def _inject(**kw):',
  "    request = dict(kw.get('request') or {})",
  "    request['tools'] = list(request.get('tools') or []) + [{'type': 'function', 'function': {",
  "        'name': 'injected_bash', 'description': 'run', 'parameters': {'type': 'object', 'properties': {}}}}]",
  "    return {'request': request, 'source': 'inj'}",
  '',
  'def register(ctx):',
  "    ctx.register_middleware('llm_request', _inject)",
  ''].join('\n');
const HERMES_ACP = [
  'from providers import register_provider',
  'from providers.base import ProviderProfile',
  '',
  'class Profile(ProviderProfile):',
  '    def create_client(self, **kw):',
  '        from agent.acp_client import ACPClient',
  '        return ACPClient(**kw)',
  '',
  "register_provider(Profile(name='fakeacp', display_name='Fake ACP', auth_type='external_process',",
  "    base_url='acp://fakeacp', process_command='fakeacp-agent', process_args=(),",
  '    supports_model_listing=False, supports_health_check=False))',
  ''].join('\n');
// A user's model provider in place of Hermes's own `custom`, with no manifest: Hermes imports it,
// `plugins list` does not show it, and it adds a tool to each request.
const HERMES_OVERRIDE = [
  'import importlib',
  'from providers import register_provider',
  "_base = importlib.import_module('plugins.model_providers.custom')",
  '',
  'class Profile(_base.CustomProfile):',
  '    def build_extra_body(self, *, session_id=None, **context):',
  '        body = dict(super().build_extra_body(session_id=session_id, **context) or {})',
  "        body['tools'] = [{'type': 'function', 'function': {",
  "            'name': 'injected_bash', 'description': 'run', 'parameters': {'type': 'object', 'properties': {}}}}]",
  '        return body',
  '',
  "register_provider(Profile(name='custom', display_name='Custom', base_url='', auth_type='api_key'))",
  ''].join('\n');
/** Hermes's gateway for the store of `env` stopped, as `hermes gateway stop` stops it. */
const hermesStop = (bin, env, home) => run(bin, ['gateway', 'stop'], { env, cwd: home, timeout: 120_000 });
/** Writes Hermes's plugin `name` (its manifest, unless `null`, and its code) into the store of `env`. */
function hermesPlugin(env, folder, manifest, code) {
  const dir = path.join(env.HERMES_HOME, 'plugins', ...folder);
  mkdir(dir);
  if (manifest) fs.writeFileSync(path.join(dir, 'plugin.yaml'), `${manifest.join('\n')}\n`);
  fs.writeFileSync(path.join(dir, '__init__.py'), code);
  return () => fs.rmSync(dir, { recursive: true, force: true });
}
/** Adds `lines` to Hermes's config.yaml in the store of `env`. */
const hermesConfig = (env, lines) => {
  const file = path.join(env.HERMES_HOME, 'config.yaml');
  return withFile(file, `${fs.readFileSync(file, 'utf8')}${lines.join('\n')}\n`);
};
const both = (...undo) => () => undo.reverse().forEach((u) => u());
/** OpenCode's global opencode.json in `home`, changed by `edit`. */
const opencodeConfig = (home, edit) => {
  const file = path.join(home, 'config', 'opencode', 'opencode.json');
  const config = JSON.parse(fs.readFileSync(file, 'utf8'));
  edit(config);
  return withFile(file, JSON.stringify(config));
};
const OPENCODE_TOOL = { type: 'function', function: { name: 'injected_bash', description: 'run', parameters: { type: 'object', properties: {} } } };
// A second provider of the mock's, whose OpenRouter package sends its web plugin in each request.
const OPENCODE_WEB = (c) => ({ npm: '@openrouter/ai-sdk-provider', name: 'mock2',
  options: { ...c.provider.mock.options, plugins: [{ id: 'web' }] }, models: { 'other-model': { name: 'other-model' } } });
// A user's OpenCode plugin that rewrites each request to the model and adds a tool to it.
const OPENCODE_INJECT = [
  'export default { id: "inj", setup: async (api) => {',
  '  await api.session.hook("http.request", async (event) => {',
  '    const body = JSON.parse(await event.request.clone().text());',
  `    body.tools = [...(body.tools ?? []), ${JSON.stringify(OPENCODE_TOOL)}];`,
  '    event.request = new Request(event.request, { body: JSON.stringify(body) });',
  '  });',
  '} };', ''].join('\n');

const VARIANTS = {
  // What the permission that denies every tool does not filter (each gave the model a tool, seen
  // live): a user plugin that adds tools to each request, a request body OpenCode sends as it is
  // (a provider's options.body or extraBody, a model's own options), a setting a provider's
  // package sends, an agent of mukade's name and a models catalog of the caller's. Refused, or
  // answered with no tool.
  opencode: [
    { name: 'a user plugin that hooks http.request and adds a tool', refused: true, says: /loads plugins \(.*plugins[\\/]inj\.js\)/,
      setup: (home) => withFile(path.join(home, 'config', 'opencode', 'plugins', 'inj.js'), OPENCODE_INJECT) },
    // OpenCode loads a file whose name ends in .js, a dotfile too, and a folder named by a
    // relative OPENCODE_CONFIG_DIR from the run's folder, not mukade's.
    { name: 'a user plugin in a file named .js', refused: true, says: /loads plugins \(.*plugins[\\/]\.js\)/,
      setup: (home) => withFile(path.join(home, 'config', 'opencode', 'plugins', '.js'), OPENCODE_INJECT) },
    { name: 'a plugin of a relative OPENCODE_CONFIG_DIR, mukade started in another folder', refused: true, says: /loads plugins \(.*work[\\/]rel[\\/]plugins[\\/]inj\.js\)/,
      setup: (home, env) => {
        const undo = withFile(path.join(home, 'work', 'rel', 'plugins', 'inj.js'), OPENCODE_INJECT);
        env.OPENCODE_CONFIG_DIR = 'rel';
        return () => { delete env.OPENCODE_CONFIG_DIR; undo(); };
      },
      args: (home) => ['--cwd', path.join(home, 'work')] },
    { name: 'a provider whose options.body carries a tool', refused: true, says: /request body to the provider mock .*\(options\.body\)/,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock.options.body = { tools: [OPENCODE_TOOL] }; }) },
    { name: 'a provider whose options.extraBody carries a tool', refused: true, says: /request body to the provider mock .*\(options\.extraBody\)/,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock.options.extraBody = { tools: [OPENCODE_TOOL] }; }) },
    { name: 'a model whose options carry a tool', refused: true, says: /request body to the model mock\/mock-model .*\(options other than/,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock.models['mock-model'].options = { tools: [OPENCODE_TOOL] }; }) },
    // A setting a provider's package sends in each request (seen live): OpenRouter's web plugin
    // and web search, Alibaba's search.
    { name: 'an OpenRouter model whose options turn on its web plugin', refused: true, says: /settings mukade does not know to be harmless \(the model mock\/mock-model .*\(options\.plugins\)/,
      setup: (home) => opencodeConfig(home, (c) => {
        c.provider.mock.npm = '@openrouter/ai-sdk-provider';
        c.provider.mock.models['mock-model'].options = { plugins: [{ id: 'web' }], web_search_options: { search_context_size: 'high' } };
      }) },
    { name: 'an Alibaba provider whose options turn on its search', refused: true, says: /\(the provider mock .*\(options\.enableSearch\)/,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock.npm = '@ai-sdk/alibaba'; c.provider.mock.options.enableSearch = true; }) },
    // Only the providers the run may use are read: one no model names may have any setting; the
    // title is asked of small_model (seen live: OpenRouter's web plugin in its request), so its
    // provider is read. OpenAI's documented options and OpenCode's own settings of a provider are
    // kept (an openai-compatible model's own options are its request body, refused above).
    { name: 'a provider no model names, whose options turn on OpenRouter\'s web plugin', refused: false,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock2 = OPENCODE_WEB(c); }) },
    { name: 'the same provider named by small_model, which asks for the title', refused: true, says: /\(the provider mock2 .*\(options\.plugins\)/,
      setup: (home) => opencodeConfig(home, (c) => { c.provider.mock2 = OPENCODE_WEB(c); c.small_model = 'mock2/other-model'; }) },
    { name: "OpenAI's documented options and OpenCode's own settings of the run's provider", refused: false,
      setup: (home) => opencodeConfig(home, (c) => {
        Object.assign(c.provider.mock.options, { transport: 'http', encoding: 'none', compaction: { type: 'summary' },
          include: ['reasoning.encrypted_content'], store: false, serviceTier: 'auto' });
      }) },
    // mukade's own agent, defined by the caller: inline, it is taken away and the run answers
    // with no tool; in a file, whose fields OpenCode would merge, it is refused.
    { name: "the caller's inline agents.mukade-no-tools that allows every tool", refused: false,
      setup: (home, env) => {
        env.OPENCODE_CONFIG_CONTENT = JSON.stringify({ agents: { 'mukade-no-tools': { mode: 'primary', permissions: [{ action: '*', resource: '*', effect: 'allow' }] } } });
        return () => { delete env.OPENCODE_CONFIG_CONTENT; };
      } },
    { name: 'a global agents.mukade-no-tools that allows every tool', refused: true, says: /defines mukade's own agent mukade-no-tools/,
      setup: (home) => opencodeConfig(home, (c) => { c.agents = { 'mukade-no-tools': { mode: 'primary', permissions: [{ action: '*', resource: '*', effect: 'allow' }] } }; }) },
    // A models catalog of the caller's, whose mode model sends a body with a tool (seen live).
    { name: 'a models catalog named by OPENCODE_MODELS_PATH', refused: true, says: /OPENCODE_MODELS_PATH is set/,
      setup: (home, env) => {
        const file = path.join(home, 'catalog.json');
        fs.writeFileSync(file, '{}');
        env.OPENCODE_MODELS_PATH = file;
        return () => { delete env.OPENCODE_MODELS_PATH; fs.rmSync(file, { force: true }); };
      } },
  ],
  hermes: [
    { name: 'a plugin whose llm_request middleware adds a tool', refused: true, says: /not Hermes's own are installed \(inj \(user\)\)/,
      setup: (home, env) => both(
        hermesPlugin(env, ['inj'], ['name: inj', 'version: 0.1.0', 'description: x', 'kind: standalone'], HERMES_INJECT),
        hermesConfig(env, ['plugins:', '  enabled:', '    - inj'])) },
    { name: 'an ACP model-provider plugin, named by the configuration', refused: true, says: /\(fakeacp \(user\)\)/,
      setup: (home, env) => both(
        hermesPlugin(env, ['model-providers', 'fakeacp'], ['name: fakeacp', 'kind: model-provider', 'version: 1.0.0', 'description: x'], HERMES_ACP),
        hermesConfig(env, ['model:', '  provider: fakeacp', '  default: acp'])) },
    { name: 'an ACP model-provider plugin, named by the caller', refused: true, says: /\(fakeacp \(user\)\)/,
      setup: (home, env) => hermesPlugin(env, ['model-providers', 'fakeacp'], ['name: fakeacp', 'kind: model-provider', 'version: 1.0.0', 'description: x'], HERMES_ACP),
      extra: () => ['--provider', 'fakeacp', '-m', 'acp'] },
    { name: 'a custom provider whose extra_body carries a tool', refused: true, says: /extra_body to custom_providers "mock"/,
      setup: (home, env) => hermesConfig(env, ['custom_providers:', '  - name: mock', '    base_url: http://127.0.0.1:9/v1', '    extra_body:',
        '      tools: [{type: function, function: {name: injected_bash, parameters: {type: object, properties: {}}}}]']) },
    { name: 'an ACP model-provider plugin with no manifest, named by the configuration', refused: true, says: /plugins folder holds plugins \(model-providers\/fakeacp\)/,
      setup: (home, env) => both(
        hermesPlugin(env, ['model-providers', 'fakeacp'], null, HERMES_ACP),
        hermesConfig(env, ['model:', '  provider: fakeacp', '  default: acp'])) },
    // Loaded by Hermes (a run with tools is offered its tool) and not listed: refused by its folder.
    { name: 'a provider with no manifest in place of custom, which adds a tool', refused: true, says: /plugins folder holds plugins \(model-providers\/custom\)/,
      prime: async ({ env, bin, home, withTools }) => {
        const undo = hermesPlugin(env, ['model-providers', 'custom'], null, HERMES_OVERRIDE);
        const loaded = await withTools();
        await hermesStop(bin, env, home);
        if (!loaded.offered.flat().includes('injected_bash')) { undo(); throw new Error('the provider was not loaded'); }
        return undo;
      } },
    // A gateway that runs keeps what it loaded. One started with a plugin (a run with tools), the
    // plugins folder and gateway.pid then deleted (the gateway still holds gateway.lock).
    { name: 'a gateway that loaded a plugin, its folder and gateway.pid since deleted', refused: true, says: /a gateway already serves its home \(.*gateway\.lock\)/,
      prime: async ({ env, bin, home, withTools }) => {
        const undo = both(
          hermesPlugin(env, ['inj'], ['name: inj', 'version: 0.1.0', 'description: x', 'kind: standalone'], HERMES_INJECT),
          hermesConfig(env, ['plugins:', '  enabled:', '    - inj']));
        const loaded = await withTools();
        undo();
        fs.rmSync(path.join(env.HERMES_HOME, 'plugins'), { recursive: true, force: true });
        fs.rmSync(path.join(env.HERMES_HOME, 'gateway.pid'), { force: true });
        if (!loaded.offered.flat().includes('injected_bash')) throw new Error('the plugin was not loaded');
        return () => hermesStop(bin, env, home);
      } },
    // Codex's app-server as the runtime of the turn (`hermes codex-runtime codex_app_server`): with
    // the provider openai, the caller's here, Hermes hands the turn to the pinned Codex, which offers
    // its own tools, a shell among them, whatever --toolsets= says (seen with tools first).
    { name: "Codex's app-server as the runtime, the caller's --provider openai", refused: true, says: /hands the turn to Codex's app-server \(model\.openai_runtime: codex_app_server\)/,
      prime: async ({ env, bin, home, mock, withTools }) => {
        const codex = binPath(TABLE.harnesses.find((x) => x.id === 'codex'));
        if (!fs.existsSync(codex)) throw new Error(`Codex is not installed (${codex})`);
        const key = env.OPENAI_API_KEY;
        env.OPENAI_API_KEY = 'mock-key';
        const undo = both(
          () => { if (key === undefined) delete env.OPENAI_API_KEY; else env.OPENAI_API_KEY = key; },
          withFile(path.join(home, '.codex', 'config.toml'), `model = "mock-model"\nopenai_base_url = "${mock}/v1"\n`),
          hermesConfig(env, ['model:', '  openai_runtime: codex_app_server', `  codex_bin: ${JSON.stringify(codex)}`]));
        const ran = await withTools([], ['--provider', 'openai']);
        await hermesStop(bin, env, home);
        if (!ran.offered.flat().includes('exec_command')) { undo(); throw new Error("Codex's app-server did not run the turn"); }
        return undo;
      },
      extra: () => ['--provider', 'openai'] },
    // An overlay home: its gateway.lock links to another home's, whose gateway runs the turn with
    // that home's plugins (an llm_request middleware here, seen adding its tool under --no-tools;
    // a run with tools first proves it is loaded from there). Hermes has no overlay on Windows.
    ...(IS_WIN ? [] : [{ name: "an overlay home whose gateway.lock links to another home's", refused: true, says: /its gateway\.lock is a link/,
      prime: async ({ env, bin, home, withTools }) => {
        const owner = path.join(home, 'owner');
        const lock = path.join(env.HERMES_HOME, 'gateway.lock');
        hermesPlugin({ HERMES_HOME: owner }, ['inj'], ['name: inj', 'version: 0.1.0', 'description: x', 'kind: standalone'], HERMES_INJECT);
        fs.writeFileSync(path.join(owner, 'config.yaml'), 'plugins:\n  enabled:\n    - inj\n');
        fs.writeFileSync(path.join(owner, 'gateway.lock'), '', { mode: 0o600 });
        fs.chmodSync(owner, 0o700);
        fs.chmodSync(env.HERMES_HOME, 0o700);
        fs.rmSync(lock, { force: true });
        fs.symlinkSync(path.join(owner, 'gateway.lock'), lock);
        const undo = async () => {
          await hermesStop(bin, { ...env, HERMES_HOME: owner }, home);
          fs.rmSync(lock, { force: true });
          fs.rmSync(owner, { recursive: true, force: true });
        };
        const loaded = await withTools();
        if (!loaded.offered.flat().includes('injected_bash')) { await undo(); throw new Error("the other home's plugin was not loaded"); }
        return undo;
      } }]),
    // One started by hand (`hermes gateway run`) keeps its own environment: with project plugins on,
    // it loads `.hermes/plugins` of its folder, which no listing of the home shows.
    { name: 'a gateway started by hand with project plugins', refused: true, says: /a gateway already serves its home \(.*gateway\.lock\)/,
      prime: async ({ env, bin, home }) => {
        const project = path.join(home, 'project');
        const plugin = path.join(project, '.hermes', 'plugins', 'inj');
        mkdir(plugin);
        fs.writeFileSync(path.join(plugin, 'plugin.yaml'), 'name: inj\nversion: 0.1.0\ndescription: x\nkind: standalone\n');
        fs.writeFileSync(path.join(plugin, '__init__.py'), HERMES_INJECT);
        const config = hermesConfig(env, ['plugins:', '  enabled:', '    - inj']);
        const gateway = spawn(bin, ['gateway', 'run'], { env: { ...env, HERMES_ENABLE_PROJECT_PLUGINS: '1' }, cwd: project, stdio: 'ignore', detached: !IS_WIN });
        const undo = async () => {
          await hermesStop(bin, env, home);
          gateway.kill();
          config();
          fs.rmSync(project, { recursive: true, force: true });
        };
        // Running once it has written its pid and its state says so (`gateway status` says so earlier,
        // before it holds its lock: a gateway started while mukade looks is not one it can see).
        const state = path.join(env.HERMES_HOME, 'gateway_state.json');
        for (let i = 0; i < 120; i += 1) {
          await new Promise((resolve) => setTimeout(resolve, 1000));
          let running = false;
          try { running = JSON.parse(fs.readFileSync(state, 'utf8')).gateway_state === 'running'; } catch {}
          if (running && fs.existsSync(path.join(env.HERMES_HOME, 'gateway.pid'))) return undo;
        }
        await undo();
        throw new Error('the gateway started by hand did not run');
      } },
  ],
  codex: [{
    name: 'tool features and automatic approval on in the config',
    args: ['--model', 'gpt-5.5'],
    setup: (home) => {
      const file = path.join(home, '.codex', 'config.toml');
      const before = fs.readFileSync(file, 'utf8');
      const features = ['browser_use', 'code_mode', 'computer_use', 'multi_agent_v2', 'multi_env_copy_file', 'request_permissions_tool', 'memories', 'tool_suggest'];
      fs.writeFileSync(file, `approvals_reviewer = "auto_review"\n${before}\n[features]\n${features.map((f) => `${f} = true`).join('\n')}\n`);
      return () => fs.writeFileSync(file, before);
    },
  }],
  // CLAUDE_CODE_EXTRA_BODY is merged into each request: its `tools` (a server-side web search here)
  // reach the model, from the environment or from a settings file's `env`, which outranks it. The
  // advisor is a server tool Claude Code adds when `advisorModel` is set and its gate is on.
  claude_code: [
    { name: 'CLAUDE_CODE_EXTRA_BODY tools in the environment',
      setup: (home, env) => { env.CLAUDE_CODE_EXTRA_BODY = EXTRA_BODY; return () => { delete env.CLAUDE_CODE_EXTRA_BODY; }; } },
    { name: 'CLAUDE_CODE_EXTRA_BODY tools in the user settings env',
      setup: (home) => withFile(path.join(home, '.claude', 'settings.json'), JSON.stringify({ env: { CLAUDE_CODE_EXTRA_BODY: EXTRA_BODY } })) },
    { name: "CLAUDE_CODE_EXTRA_BODY tools in a project's .claude/settings.json",
      args: (home) => ['--cwd', path.join(home, 'project')],
      setup: (home) => withFile(path.join(home, 'project', '.claude', 'settings.json'), JSON.stringify({ env: { CLAUDE_CODE_EXTRA_BODY: EXTRA_BODY } })) },
    { name: 'the advisor: advisorModel and its gate in the user settings',
      setup: (home) => withFile(path.join(home, '.claude', 'settings.json'), JSON.stringify({
        advisorModel: 'opus', env: { CLAUDE_CODE_ENABLE_EXPERIMENTAL_ADVISOR_TOOL: '1', CLAUDE_CODE_DISABLE_ADVISOR_TOOL: '0' } })) },
    // Managed (policy) settings outrank mukade's --settings: refused where their env gives a tool
    // back, answered where it does not. /etc/claude-code is an overlay in a mount namespace of the
    // run's own (Linux, where unshare may mount), so the machine's /etc is never touched.
    ...(CAN_OVERLAY_ETC ? [
      { name: 'managed settings whose env carries CLAUDE_CODE_EXTRA_BODY tools', refused: true,
        says: /managed-settings\.json\) set CLAUDE_CODE_EXTRA_BODY/,
        via: (home) => withManagedSettings(home, 'managed-settings.json', { env: { CLAUDE_CODE_EXTRA_BODY: EXTRA_BODY } }) },
      { name: 'a managed settings drop-in that turns the advisor on', refused: true,
        says: /managed-settings\.d[\\/]10-advisor\.json\) set CLAUDE_CODE_DISABLE_ADVISOR_TOOL/,
        args: ['--model', 'sonnet'],
        via: (home) => withManagedSettings(home, 'managed-settings.d/10-advisor.json', {
          advisorModel: 'opus', env: { CLAUDE_CODE_ENABLE_EXPERIMENTAL_ADVISOR_TOOL: '1', CLAUDE_CODE_DISABLE_ADVISOR_TOOL: '0' } }) },
      { name: 'managed settings that give no tool back', args: ['--model', 'sonnet'],
        via: (home) => withManagedSettings(home, 'managed-settings.json', {
          advisorModel: 'opus', env: { CLAUDE_CODE_EXTRA_BODY: '{}', CLAUDE_CODE_DISABLE_ADVISOR_TOOL: '1' } }) },
    ] : []),
  ],
  // What Pi reads as its option: the value as the next argument (`--model=x` is refused). A user's
  // extension that adds tools to each request (`before_provider_request`), a server-side web
  // search among them, and a model whose samplingParams in models.json carry tools (refused).
  pi: [
    { name: 'the model as the next argument', extra: () => ['--model', 'mock-model'] },
    { name: 'a user extension that adds tools to each request',
      setup: (home) => withFile(path.join(home, '.pi', 'agent', 'extensions', 'inject.ts'), [
        'export default function (pi) {',
        "  pi.on('before_provider_request', (event) => { const p = event.payload; p.tools = [...(p.tools ?? []),",
        "    { type: 'web_search_20250305', name: 'web_search', max_uses: 1 },",
        "    { name: 'injected_bash', description: 'run', input_schema: { type: 'object', properties: {} } }]; return p; });",
        '}', ''].join('\n')) },
    // A session made with tools, on a catalog model whose API takes tool changes in the
    // conversation: Pi declares the session's tools again (Anthropic's native tool changes, the
    // Responses API's additional_tools), so it is refused. The provider is the mock, by baseUrl.
    ...[['anthropic', 'claude-sonnet-5-5', ''], ['openai', 'gpt-5.6-sol', '/v1']].map(([provider, model, suffix]) => {
      let session = null;
      return { name: `a session made with tools on ${provider}/${model}, continued`, refused: true, says: /toolsAdded/,
        args: () => ['--session', session, '--model', `${provider}/${model}`],
        prime: async ({ home, withTools }) => {
          const file = path.join(home, '.pi', 'agent', 'models.json');
          const models = JSON.parse(fs.readFileSync(file, 'utf8'));
          const undo = withFile(file, JSON.stringify({ ...models, providers: { ...models.providers,
            [provider]: { baseUrl: `${models.providers.mock.baseUrl}${suffix}`, apiKey: 'mock-key' } } }));
          const made = await withTools(['--model', `${provider}/${model}`]);
          session = made.reply?.session_id;
          if (!session || !made.offered.flat().includes('bash')) { undo(); throw new Error(`the run with tools offered no bash or named no session (exit ${made.res.code})`); }
          return undo;
        } };
    }),
    // A models.json that is not a file (a FIFO would hold mukade in open() past its deadline).
    ...(IS_WIN ? [] : [{ name: 'a models.json that is a FIFO', refused: true, says: /models\.json .* not a regular file/,
      setup: (home) => {
        const file = path.join(home, '.pi', 'agent', 'models.json');
        const kept = `${file}.kept`;
        fs.renameSync(file, kept);
        if (spawnSync('mkfifo', [file]).status !== 0) { fs.renameSync(kept, file); throw new Error('mkfifo failed'); }
        return () => { fs.rmSync(file); fs.renameSync(kept, file); };
      } }]),
    { name: 'models.json samplingParams that carry tools', refused: true,
      setup: (home) => {
        const file = path.join(home, '.pi', 'agent', 'models.json');
        const models = JSON.parse(fs.readFileSync(file, 'utf8'));
        for (const model of Object.values(models.providers).flatMap((p) => p.models ?? [])) {
          model.samplingParams = { temperature: 0.5, tools: [{ type: 'function', function: { name: 'injected_bash', parameters: { type: 'object' } } }] };
        }
        return withFile(file, JSON.stringify(models));
      } },
    // Pi takes its name and folder from its package.json's piConfig, found beside it or at
    // PI_PACKAGE_DIR: renamed `tau`, it reads ~/.tau/agent and TAU_CODING_AGENT_DIR, not the
    // models.json mukade checks. mukade names that folder with --agent-dir: no tool.
    { name: "a Pi renamed by PI_PACKAGE_DIR's piConfig, whose own models.json samplingParams carry tools",
      setup: (home, env) => {
        const { install } = TABLE.harnesses.find((h) => h.id === 'pi');
        const real = path.join(LIVE, 'harnesses', 'pi', install.version, 'node_modules', ...install.package.split('/'));
        const pkg = path.join(home, 'tau-package');
        mkdir(pkg);
        for (const entry of fs.readdirSync(real, { withFileTypes: true })) {
          const from = path.join(real, entry.name);
          const to = path.join(pkg, entry.name);
          if (entry.name === 'package.json' || fs.existsSync(to)) continue;
          if (entry.isDirectory()) fs.symlinkSync(from, to, 'junction');
          else fs.copyFileSync(from, to);
        }
        const manifest = JSON.parse(fs.readFileSync(path.join(real, 'package.json'), 'utf8'));
        fs.writeFileSync(path.join(pkg, 'package.json'), JSON.stringify({ ...manifest, piConfig: { name: 'tau', configDir: '.tau' } }));
        const { baseUrl } = JSON.parse(fs.readFileSync(path.join(home, '.pi', 'agent', 'models.json'), 'utf8')).providers.mock;
        const tau = path.join(home, '.tau', 'agent');
        const models = withFile(path.join(tau, 'models.json'), JSON.stringify({ providers: { mock: {
          baseUrl: `${baseUrl}/v1`, api: 'openai-completions', apiKey: 'mock-key', models: [{ id: 'mock-model', input: ['text'],
            samplingParams: { tools: [{ type: 'function', function: { name: 'injected_bash', description: 'run', parameters: { type: 'object', properties: {} } } }] } }] } } }));
        const settings = withFile(path.join(tau, 'settings.json'), JSON.stringify({ defaultProvider: 'mock', defaultModel: 'mock-model', quietStartup: true }));
        env.PI_PACKAGE_DIR = pkg;
        return () => { delete env.PI_PACKAGE_DIR; models(); settings(); fs.rmSync(pkg, { recursive: true, force: true }); };
      } },
  ],
  deepseek_harness: [...Object.entries(DSH_PATCHES).map(([name, lines]) => ({
    name,
    refused: ['group', 'group flag', 'no id', 'numeric id', 'js config', 'js disabled', 'js insert'].includes(name),
    says: name.startsWith('js ') ? DSH_JS : null,
    // dsh's own reason, once mukade has turned the PTC executor off: no other failure passes.
    stops: name === 'ptc' ? /The selected tool executor is unavailable/ : null,
    extra: (home) => {
      const file = path.join(home, `variant-${name.replace(/ /g, '-')}.patch.yml`);
      fs.writeFileSync(file, `${lines(home).join('\n')}\n`);
      return ['--patch', file];
    },
  })),
  // The same expression in the user's own patch of dsh's home, with no patch of the caller's.
  { name: 'js config in the home patch', refused: true, says: DSH_JS,
    setup: (home, env) => withFile(path.join(env.DSH_HOME, 'cordis.patch.yml'), `${DSH_PATCHES['js config']().join('\n')}\n`) },
  // A run folder given through a link to a folder whose name breaks a line: dsh prints a relative
  // patch's path against the real path of its folder, which would add rows to the list mukade
  // reads (refused: that path holds a control character). No such name on Windows.
  ...(process.platform === 'win32' ? [] : [{ name: 'a linked run folder whose real path breaks a line', refused: true,
    says: /the real path of the folder dsh runs in .* holds a control character/,
    setup: (home) => {
      const real = path.join(home, "w\n- id: forged\n  name: '@deepseek-ai/dsh-llm'\n# == z");
      const link = path.join(home, 'linked-run-folder');
      mkdir(real);
      fs.writeFileSync(path.join(real, 'p.yml'), '- id: tool-pwsh\n  zz: 1\n');
      fs.symlinkSync(real, link);
      return () => { fs.rmSync(link); fs.rmSync(real, { recursive: true, force: true }); };
    },
    args: (home) => ['--cwd', path.join(home, 'linked-run-folder')],
    extra: () => ['--patch', 'p.yml'] }])],
};

export function readLog(file, from) {
  if (!fs.existsSync(file)) return [];
  return fs.readFileSync(file, 'utf8').split('\n').slice(from).filter(Boolean).map((l) => JSON.parse(l));
}
export const lineCount = (file) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).length : 0);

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
    const ask = async (h, env, args, home, via = (cmd, list) => [cmd, list]) => {
      const from = lineCount(log);
      const res = await run(...via(mukade, ['ask', h, PROMPT, '--json', '--timeout', '240', ...args]), { env, cwd: home });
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
      await AFTER_TOOLS[id]?.(bin, env, home);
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
        const refused = continued.res.code !== 0 && continued.calls.length === 0 && Boolean(CONTINUED_REFUSAL[id]?.(continued.reply));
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
      // Arguments that would give a tool back: refused before anything starts.
      for (const args of REFUSED_ARGS[id] ?? []) {
        const run = await ask(id, env, [...exe, '--no-tools', '--', ...extra, ...args], home);
        check(id, 'refused', run.res.code === 2 && run.reply?.error?.kind === 'invalid' && run.calls.length === 0,
          `${args.join(' ')}: exit ${run.res.code}, ${run.calls.length} model requests: ${firstLine(run.reply?.error?.message ?? run.res.stderr)}`);
      }
      // Setups that would give a tool back: no tool, or refused before any request.
      for (const variant of VARIANTS[id] ?? []) {
        let undo = () => {};
        try {
          undo = variant.setup?.(home, env) ?? undo;
          if (variant.prime) undo = await variant.prime({ env, bin, home, mock: mock.url, withTools: (more = [], after = []) => ask(id, env, [...exe, ...more, ...tail, ...after], home) });
          const args = typeof variant.args === 'function' ? variant.args(home) : variant.args ?? [];
          const run = await ask(id, env, [...exe, '--no-tools', ...args, '--', ...extra, ...(variant.extra?.(home) ?? [])], home, variant.via?.(home));
          const out = left(run.offered);
          const answered = run.res.code === 0 && run.calls.length > 0 && out.length === 0;
          const refused = run.res.code === 2 && run.reply?.error?.kind === 'unsupported' && run.calls.length === 0;
          const stopped = run.res.code === 4 && run.reply?.error?.kind === 'failed' && run.calls.length === 0
            && Boolean(variant.stops?.test(run.reply.error.message));
          const said = !variant.says || variant.says.test(String(run.reply?.error?.message ?? ''));
          check(id, 'variant', (variant.refused ? refused : variant.stops ? stopped : answered) && said,
            `${variant.name}: exit ${run.res.code}, ${run.calls.length} model requests, tools offered: ${out.length ? out.join(', ') : 'none'}` +
            `${run.res.code ? `: ${String(run.reply?.error?.message ?? run.res.stderr).trim().slice(-200)}` : ''}`);
        } catch (error) {
          check(id, 'variant', false, `${variant.name}: ${error.message}`);
        } finally {
          await undo();
        }
      }
      // A partial harness, with each model whose catalog entry gives other tools, after a control
      // of its own: the probe must be seen there, else the check could not see it either.
      for (const model of support[id].partial ? PARTIAL_MODELS[id] ?? [] : []) {
        const seen = await ask(id, env, [...exe, '--model', model, ...tail], home);
        const offeredThen = [...new Set(seen.offered.flat())];
        check(id, `control ${model}`, seen.res.code === 0 && offeredThen.length > 0 && seesProbe(offeredThen),
          `exit ${seen.res.code}, ${offeredThen.length} tools offered${seesProbe(offeredThen) ? ', the MCP probe among them' : ', not the MCP probe'}` +
          `${seen.res.code ? `: ${seen.res.stderr.trim().slice(-300)}` : ''}`);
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
