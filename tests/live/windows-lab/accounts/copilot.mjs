// The current VS Code Copilot agent may write events.jsonl outside the Code store.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { lab, env, options, root, home, write, run, read, lines } from './profiles.mjs';
import { setTimeout as wait } from 'node:timers/promises';

const ide = options.only === 'antigravity_ide';
const id = ide ? 'antigravity_ide' : 'vscode_copilot';
if (options.only && options.only !== id) throw Error('Choose --only antigravity_ide or --only vscode_copilot');
if (fs.existsSync(path.join(root, id + '.fixture'))) throw Error('Use a profile without fixtures');
const dir = ide ? env.MUKADE_AGY_IDE_HOME : env.MUKADE_VSCODE_COPILOT_HOME;
const tag = options.verify || randomBytes(4).toString('hex');
if (!/^[a-f0-9]{8}$/.test(tag)) throw Error('Expected the eight-character QA code');
const question =
  'MUKADEQA ' +
  tag +
  ' ' +
  id +
  '. No tools. In CSV row "alpha,beta",73,34 add the two numeric fields. Reply with only the sum.';
const start = performance.now();
if (!options.verify) {
  if (options.native && (options.live || options.bridge)) throw Error('Choose one authentication mode');
  if (!options.native && (ide || !options.live || !/^http:\/\/127\.0\.0\.1:[0-9]+$/.test(options.bridge)))
    throw Error('Use --native, guarded.mjs --live --copilot or --verify <code>');
  if (fs.readdirSync(dir).length) throw Error('Choose a fresh --run for the client');
  const bin = ide ? path.join(lab, 'ide', 'Antigravity IDE.exe') : path.join(lab, 'code', 'Code.exe');
  if (!fs.existsSync(bin)) throw Error('Missing desktop client. Install with -DesktopClients');
  const data = ide ? path.join(root, 'ideprofile') : path.dirname(dir);
  write(path.join(data, 'User', 'settings.json'), {
    'telemetry.telemetryLevel': 'off',
    'workbench.startupEditor': 'none',
    'extensions.autoUpdate': false,
    'update.mode': 'none',
  });
  write(path.join(root, 'question.txt'), question);
  if (options.native) console.log('Complete sign-in in the test window and send the following in a new chat.');
  else {
    const model = {
      id: 'openai/gpt-4.1-mini',
      name: 'QA GPT',
      url: options.bridge + '/v1/chat/completions',
      toolCalling: true,
      vision: false,
      maxInputTokens: 128000,
      maxOutputTokens: 16000,
    };
    write(path.join(root, 'model.json'), model);
    console.log(
      'VS Code > Add Models > Custom Endpoint. Group: Mukade Lab. Local placeholder: qa-local-only. Chat Completions. Replace the first model in models with the contents of model.json, save and send the following in a new chat. See README.',
    );
    console.log(JSON.stringify(model, null, 2));
  }
  console.log(question);
  const child = spawn(
    bin,
    [
      '--user-data-dir',
      data,
      '--extensions-dir',
      ide ? path.join(root, 'ideext') : path.join(lab, 'extensions'),
      '--skip-welcome',
      '--skip-release-notes',
      '--new-window',
    ],
    { env, cwd: root, stdio: 'ignore', detached: true },
  );
  child.unref();
}
function nativeEvents() {
  const state = path.join(home, '.copilot', 'session-state');
  if (!fs.existsSync(state)) return false;
  for (const session of fs.readdirSync(state)) {
    const file = path.join(state, session, 'events.jsonl');
    if (!fs.existsSync(file)) continue;
    let found = false;
    for (const line of fs.readFileSync(file, 'utf8').split(/\r?\n/)) {
      let row;
      try {
        row = JSON.parse(line);
      } catch {
        continue;
      }
      if (row.type === 'user.message') found = JSON.stringify(row.data).includes('MUKADEQA ' + tag);
      if (found && row.type === 'assistant.message' && row.data?.content?.trim?.() === '107') return true;
    }
  }
  return false;
}
let result, firstAnswer;
do {
  const list = run(['list', id]);
  const rows = list.code === 0 ? lines(list.out) : [];
  const nativeAnswer = ide ? null : nativeEvents();
  let readback;
  for (const row of rows) {
    const r = read(id, row.id, [tag, '107']);
    if (r.ok) {
      readback = r;
      break;
    }
  }
  const stage = readback ? 'dump' : list.code !== 0 ? 'list-failed' : nativeAnswer ? 'native-only' : 'no-answer';
  result = {
    id,
    stage,
    nativeAnswer,
    listed: list.code === 0 ? rows.length : null,
    readback,
    ok: !!readback,
  };
  if (options.verify || readback) break;
  if (nativeAnswer) firstAnswer ??= performance.now();
  if (firstAnswer && performance.now() - firstAnswer > 15000) break;
  await wait(2500);
} while (performance.now() - start < 480000);
result.ms = Math.round(performance.now() - start);
write(path.join(root, ide ? 'ide.json' : 'copilot.json'), result);
console.log(JSON.stringify(result));
if (!result.ok) process.exitCode = 1;
