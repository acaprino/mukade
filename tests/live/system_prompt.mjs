#!/usr/bin/env node
// `mukade ask <harness> --system` against the real harnesses: the text reaches the model as
// instructions of the system, whole, and never as words of the user.
//
//   node tests/live/run.mjs --install-only --mukade <path>   (installs the pinned harnesses once)
//   node tests/live/system_prompt.mjs --mukade <path> [--harness <id>,...]
//
// Every harness talks to the live runner's mock provider (mock-model.mjs), which logs each request
// it gets. For each harness that `mukade harnesses --json` says takes a system prompt (`system`):
//
//   system     `mukade ask <harness> --system <one line>`: an answer, and a model request carries
//              the line where the API puts the system's instructions (`system` of Anthropic
//              Messages, `instructions` or a developer or system item of Responses, a system or
//              developer message of Chat Completions), and none carries it as a user's message.
//   file       `--system-file <file>`, a text of several lines with quotes, a percent sign and
//              angle brackets: the same, and the text is there whole, character for character.
//   no-tools   the same file with `--no-tools`: the same.
//
// A harness with no way to take one must refuse it before anything starts: exit 2, kind
// `unsupported`, and no request reaches the mock.
//
// Exit 0 when every check passed, 1 when one failed, 2 when the run could not start.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { startMock } from './mock-model.mjs';
import { AFTER_TOOLS, PROMPT, TABLE, baseEnv, binPath, isModelCall, lineCount, mkdir, prepare, readLog, run } from './no_tools.mjs';

const LINE = 'ZEBRA-7 Answer as a zebra would.';
const TEXT = 'ZEBRA-9 Follow this contract.\nSecond line: say "striped", keep 100% of it, and <never> skip & step.\n';

/** Every text a request carries as the system's instructions, and every one it carries as a user's. */
export function texts(body) {
  const system = [];
  const user = [];
  const all = (value, into) => {
    if (typeof value === 'string') into.push(value);
    else if (Array.isArray(value)) value.forEach((item) => all(item, into));
    else if (value && typeof value === 'object') Object.values(value).forEach((item) => all(item, into));
  };
  all(body?.system, system);
  all(body?.instructions, system);
  for (const item of [...(Array.isArray(body?.messages) ? body.messages : []), ...(Array.isArray(body?.input) ? body.input : [])]) {
    if (item?.role === 'system' || item?.role === 'developer') all(item.content, system);
    else if (item?.role === 'user') all(item.content, user);
  }
  if (typeof body?.input === 'string') user.push(body.input);
  return { system, user };
}

async function main() {
  const { values: opts } = parseArgs({ options: { mukade: { type: 'string' }, harness: { type: 'string' }, keep: { type: 'boolean' } } });
  if (!opts.mukade || !fs.existsSync(opts.mukade)) {
    console.error('usage: node tests/live/system_prompt.mjs --mukade <path> [--harness <id>,...] [--keep]');
    return 2;
  }
  const mukade = path.resolve(opts.mukade);
  const only = opts.harness ? new Set(opts.harness.split(',')) : null;
  const runDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mukade-system-'));
  const log = path.join(runDir, 'mock-requests.jsonl');
  const file = path.join(runDir, 'system.md');
  fs.writeFileSync(file, TEXT);
  const mock = await startMock(log);
  const results = [];
  const check = (harness, name, ok, detail) => {
    results.push({ harness, check: name, ok, detail });
    console.log(`${ok ? 'pass' : 'FAIL'}  ${harness.padEnd(17)} ${name.padEnd(9)} ${detail}`);
  };
  try {
    const listed = await run(mukade, ['harnesses', '--json'], { env: baseEnv(path.join(runDir, 'probe-home'), {}), cwd: runDir });
    const support = Object.fromEntries(JSON.parse(listed.stdout).harnesses.map((row) => [row.harness, row]));
    const ask = async (h, env, args, home) => {
      const from = lineCount(log);
      const res = await run(mukade, ['ask', h, PROMPT, '--json', '--timeout', '240', ...args], { env, cwd: home });
      let reply = null;
      try { reply = JSON.parse(res.stdout.trim().split('\n').pop()); } catch {}
      return { res, reply, calls: readLog(log, from).filter(isModelCall) };
    };
    // The text, where the system's instructions go in some request, and in no user's message.
    const carried = (harness, name, { res, reply, calls }, text) => {
      const seen = calls.map((call) => texts(call.body));
      const asSystem = seen.filter((t) => t.system.some((s) => s.includes(text))).length;
      const asUser = seen.filter((t) => t.user.some((s) => s.includes(text))).length;
      check(harness, name, res.code === 0 && asSystem > 0 && asUser === 0 && /MOCK-REPLY/.test(reply?.text ?? ''),
        `exit ${res.code}, ${calls.length} model requests, the text whole among the system's instructions in ${asSystem}, in a user's message in ${asUser}` +
        `${res.code ? `: ${String(reply?.error?.message ?? res.stderr).trim().slice(-300)}` : ''}`);
    };

    for (const [id, row] of Object.entries(support)) {
      if (only && !only.has(id)) continue;
      const home = path.join(runDir, id);
      if (!row.system?.supported) {
        if (!row.ask) continue;
        // Refused before anything starts: no executable is needed, and none is given.
        mkdir(home);
        const { res, reply, calls } = await ask(id, baseEnv(home, {}), ['--system', LINE], home);
        check(id, 'refused', res.code === 2 && reply?.ok === false && reply.error?.kind === 'unsupported' && calls.length === 0
          && reply.error.message.includes(`(${id})`),
        `exit ${res.code}, ${calls.length} requests: ${reply?.error?.message ?? res.stderr.trim()}`);
        continue;
      }
      const h = TABLE.harnesses.find((x) => x.id === id);
      if (!h) { check(id, 'setup', false, 'takes a system prompt, but the live table does not install it'); continue; }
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
      carried(id, 'system', await ask(id, env, [...exe, '--system', LINE, ...tail], home), LINE);
      carried(id, 'file', await ask(id, env, [...exe, '--system-file', file, ...tail], home), TEXT.trimEnd());
      // What a run with tools leaves that a run with --no-tools refuses (Hermes's gateway).
      await AFTER_TOOLS[id]?.(bin, env, home);
      if (row.no_tools?.supported) carried(id, 'no-tools', await ask(id, env, [...exe, '--no-tools', '--system-file', file, ...tail], home), TEXT.trimEnd());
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
