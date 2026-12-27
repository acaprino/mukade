// Sign-in stays in the client. Never record the device flow or its output.
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import { env, ids, root, work, harnesses, write } from './profiles.mjs';
const commands = {
  codex: ['login'],
  claude_code: ['auth', 'login'],
  antigravity: ['login'],
  pi: [],
  hermes: ['model'],
  opencode: ['auth', 'login', 'opencode', '--standalone'],
};
if (ids.length !== 1 || !Object.hasOwn(commands, ids[0]))
  throw Error('Use --only with one of ' + Object.keys(commands).join(', '));
const id = ids[0];
const marker = path.join(root, '.mode');
if (
  (fs.existsSync(marker) && fs.readFileSync(marker, 'utf8') !== 'native') ||
  fs.existsSync(path.join(root, id + '.fixture'))
)
  throw Error('Use a clean --run');
const bin = env[harnesses[id][3]];
if (!bin) throw Error('Missing client');
write(marker, 'native');
if (id === 'pi') console.log('Use /login, then /quit when finished.');
const shell = bin.endsWith('.cmd');
const result = spawnSync(
  shell ? process.env.ComSpec : bin,
  shell ? ['/d', '/c', '"%QA_CLIENT%" ' + commands[id].join(' ')] : commands[id],
  { cwd: work, env: { ...env, QA_CLIENT: bin }, stdio: 'inherit', windowsVerbatimArguments: shell },
);
process.exitCode = result.status ?? 1;
