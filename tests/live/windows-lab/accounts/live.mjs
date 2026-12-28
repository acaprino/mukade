// One genuine, tool-free request followed by list and dump of the very same session.
import fs from 'node:fs';
import { configureHarness } from './harness-config.mjs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { options, ids, root, work, env, harnesses, write, run, read } from './profiles.mjs';

if (!!options.live === !!options.native)
  throw Error('Choose exactly one of --live (OpenRouter) and --native (existing test profile)');
if (options.bridge && (!options.live || !/^http:\/\/127\.0\.0\.1:[0-9]+$/.test(options.bridge)))
  throw Error('The optional bridge must be a loopback origin');
if (options['codex-switch'] && options['codex-readonly']) throw Error('Pick one Codex test');
if (
  (options['codex-switch'] || options['codex-readonly']) &&
  (!options.resume || !options.bridge || !ids.includes('codex'))
)
  throw Error('Use --resume with a tool-rejecting local bridge for Codex');
if (
  options.zen &&
  (!options.native ||
    ids.length !== 1 ||
    ids[0] !== 'opencode' ||
    !/^opencode\/[a-zA-Z0-9._-]+-free$/.test(options.zen))
)
  throw Error('Use --native --only opencode --zen opencode/<name>-free');
const api = options.bridge || 'https://openrouter.ai/api';
const secret = options.native ? undefined : options.bridge ? 'qa-local-only' : process.env.OPENROUTER_API_KEY;
if (options.live && !secret) throw Error('Missing OPENROUTER_API_KEY');
const model = 'openai/gpt-4.1-mini',
  claude = 'anthropic/claude-haiku-4.5';
const marker = path.join(root, '.mode');
const consoleLogin = options.zen && fs.existsSync(marker) && fs.readFileSync(marker, 'utf8') === 'native';
const mode = options.zen && !consoleLogin ? 'zen' : options.native ? 'native' : api;
if (fs.existsSync(marker) && fs.readFileSync(marker, 'utf8') !== mode)
  throw Error('Use a new --run when changing authentication mode');
write(marker, mode);
// Parallel invocations may share this empty test project.
for (let i = 0; !fs.existsSync(path.join(work, '.git', 'HEAD')); i++) {
  if (i === 5) throw Error('git init failed');
  const git = spawnSync('git', ['init', '--quiet'], { env, cwd: work, windowsHide: true });
  if (git.status !== 0) await new Promise((r) => setTimeout(r, 300));
}
const report = path.join(root, 'live.jsonl');
let failed = false;
function record(result) {
  if (result.ok === false || result.stage === 'missing-executable') failed = true;
  const line = JSON.stringify(result);
  fs.appendFileSync(report, line + '\n');
  console.log(line);
}
function configure(id, extra) {
  return configureHarness(id, extra, { options, api, secret, claude, model });
}
for (const id of ids) {
  if (options.resume && !['codex', 'claude_code'].includes(id)) continue;
  const test = {
    id,
    time: new Date().toISOString(),
    mode: options.zen ? 'zen' : options.native ? 'native' : 'openrouter',
  };
  if (['antigravity_ide', 'vscode_copilot'].includes(id)) {
    record({ ...test, stage: 'source-only', ok: null });
    continue;
  }
  if (!env[harnesses[id][3]]) {
    record({ ...test, stage: 'missing-executable', ok: null });
    continue;
  }
  if (id === 'antigravity' && !options.native) {
    record({ ...test, stage: 'needs-google-login', ok: null });
    continue;
  }
  if (options.resume) {
    if (options.native) throw Error('Use an isolated OpenRouter profile for transfer checks');
    const from = id === 'codex' ? 'claude_code' : 'codex';
    const dest = path.join(root, 'transfers', from + '-to-' + id, 'destination');
    const copied = run(['list', id, '--root', dest]);
    const transferred = path.join(path.dirname(dest), 'last-session.txt');
    const latest = fs.existsSync(transferred) ? fs.readFileSync(transferred, 'utf8') : null;
    const row = copied.out
      .trim()
      .split(/\r?\n/)
      .filter(Boolean)
      .map((s) => JSON.parse(s))
      .find((r) => !latest || r.id === latest);
    if (!row) {
      record({ ...test, stage: 'missing-transfer', ok: false });
      continue;
    }
    const prior = run(['dump', id, row.id, '--root', dest]);
    const nonce = JSON.stringify(prior.json?.messages ?? []).match(/MUKADEQA ([a-f0-9]{8}) /)?.[1];
    if (!nonce) {
      record({ ...test, stage: 'missing-nonce', ok: false });
      continue;
    }
    const extra = {};
    if (id === 'codex') env.CODEX_HOME = dest;
    else env.CLAUDE_CONFIG_DIR = dest;
    const flags = configure(id, extra);
    const question =
      'MUKADEQA follow-up. Return only the eight-character code immediately after MUKADEQA in the first user message. Do not use tools.';
    // The imported thread does not carry multi_agent_version. Keep the refusal of
    // --no-tools visible. A separate, explicit run can use the read-only sandbox.
    const sandbox = id === 'codex' && !!(options['codex-readonly'] || options['codex-switch']);
    if (sandbox && !options.bridge) throw Error('Use a loopback test bridge with tool rejection');
    const scope = sandbox ? ['--', '-c', 'sandbox_mode="read-only"', '--disable', 'multi_agent'] : [];
    const resumed = run(
      [
        'ask',
        id,
        '--session',
        row.id,
        ...(sandbox ? [] : ['--no-tools']),
        '--timeout',
        '165',
        '--json',
        '--cwd',
        work,
        question,
        ...flags,
        ...scope,
      ],
      220000,
      extra,
    );
    const answerCorrect = resumed.json?.text?.trim() === nonce;
    const after = read(id, row.id, [nonce, 'follow-up']);
    record({
      ...test,
      stage: 'resume',
      sandbox,
      from,
      ms: resumed.ms,
      exit: resumed.code,
      answerCorrect,
      readback: after,
      ok: resumed.code === 0 && answerCorrect && after.ok && after.messages >= 4,
      reason: resumed.json?.error?.kind,
      providerMismatch: resumed.err.includes('Cannot change this thread'),
      unknownAgentStatus: resumed.err.includes('does not say whether'),
    });
    continue;
  }
  const tag = randomBytes(4).toString('hex');
  const prompt =
    'MUKADEQA ' +
    tag +
    ' ' +
    id +
    '. No tools. In CSV row "alpha,beta",73,34 add the two numeric fields. Reply with only the sum.';
  const extra = {};
  const flags = configure(id, extra);
  const args = [
    'ask',
    id,
    '--json',
    '--timeout',
    '165',
    '--cwd',
    work,
    ...(id === 'antigravity' ? [] : ['--no-tools']),
    prompt,
    ...flags,
  ];
  const r = run(args, 220000, extra);
  const answer = r.json?.text?.trim();
  const sid = r.json?.session_id;
  const result = {
    ...test,
    ms: r.ms,
    exit: r.code,
    version: r.json?.harness_version,
    model: r.json?.reported_model || r.json?.model || options.zen,
    stage: 'ask',
    ok: false,
    answerCorrect: answer === '107',
    sessionId: !!sid,
  };
  if (r.code === 0 && r.json?.ok && sid) {
    const check = read(id, sid, [tag, '107']);
    Object.assign(result, { stage: check.stage, readback: check, ok: result.answerCorrect && check.ok });
    if (id === 'hermes' && !check.ok) {
      const all = run(['list', id, '--children']);
      const dump = run(['dump', id, sid]);
      result.internalOnly =
        all.code === 0 && all.out.includes(sid) && JSON.stringify(dump.json?.messages || []).includes(tag);
    }
  } else if (/could not list Hermes/.test(r.err)) result.reason = 'plugins-timeout';
  else if (/Gateway starting/.test(r.err)) result.reason = 'gateway-startup';
  else if (/free usage limit reached/i.test(r.err)) result.reason = 'free-limit';
  else if (id === 'deepseek_harness' && /DEEPSEEK_API_KEY/.test(r.err)) result.reason = 'deepseek-key-required';
  else if (id === 'hermes' && /no (?:api |provider )?credentials|no .*api key|credentials .*configured/i.test(r.err))
    result.reason = 'provider-credentials-required';
  else if (r.code !== 0)
    result.reason = /unauthenticated|sign[ -]?in|authentication|log[ -]?in|unauthorized|oauth/i.test(r.err)
      ? 'auth-required'
      : /timeout|timed out/i.test(r.err)
        ? 'timeout'
        : 'command-failed';
  record(result);
}
if (failed) process.exitCode = 1;
