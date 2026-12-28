// Report only status fields from official CLIs. Keep all raw output in memory.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { env, harnesses, ids, options, root, work, write } from './profiles.mjs';

const commands = {
  opencode: ['auth', 'list', '--format', 'json', '--standalone'],
  codex: ['login', 'status'],
  claude_code: ['auth', 'status', '--json'],
  antigravity: ['login', '--status'],
};
const selected = options.only ? ids : ['codex', 'claude_code', 'antigravity'];
if (selected.some((id) => !Object.hasOwn(commands, id)))
  throw Error('Choose among ' + Object.keys(commands).join(', '));
const marker = path.join(root, '.mode');
if (fs.existsSync(marker) && fs.readFileSync(marker, 'utf8') !== 'native')
  throw Error('Choose a native test profile');
write(marker, 'native');

function status(id) {
  const bin = env[harnesses[id][3]];
  if (!bin) return { state: 'missing-client' };
  const shell = bin.endsWith('.cmd');
  const proc = spawnSync(
    shell ? process.env.ComSpec : bin,
    shell ? ['/d', '/c', '"%QA_CLIENT%" ' + commands[id].join(' ')] : commands[id],
    {
      cwd: work, env: { ...env, QA_CLIENT: bin }, encoding: 'utf8', windowsHide: true,
      windowsVerbatimArguments: shell, timeout: 30000,
    },
  );
  if (proc.error) return { state: 'command-error' };
  const text = proc.stdout + '\n' + proc.stderr;
  if (proc.status === 0 && id === 'opencode') {
    try {
      const entries = JSON.parse(proc.stdout);
      if (Array.isArray(entries)) {
        const connections = entries.find((item) => item.id === 'opencode')?.connections ?? [];
        if (connections.some((item) => item.method === 'oauth'))
          return { state: 'signed-in', method: 'opencode-oauth', plan: 'unknown' };
        if (!connections.length) return { state: 'signed-out' };
      }
    } catch {}
  }
  if (id === 'claude_code') {
    try {
      const info = JSON.parse(proc.stdout);
      if (info.loggedIn === false) return { state: 'signed-out' };
      if (info.loggedIn === true && proc.status === 0)
        return {
          state: 'signed-in',
          method: info.authMethod === 'claude.ai' ? 'claude.ai' : 'other',
          plan: ['free', 'pro', 'max', 'team', 'enterprise'].includes(info.subscriptionType)
            ? info.subscriptionType : 'unknown',
        };
    } catch {}
  }
  if (/not (logged|signed) in|not authenticated/i.test(text)) return { state: 'signed-out' };
  if (proc.status === 0 && id === 'codex' && /logged in using chatgpt/i.test(text))
    return { state: 'signed-in', method: 'chatgpt', plan: 'unknown' };
  if (proc.status === 0 && id === 'antigravity')
    return { state: 'signed-in', method: 'google', plan: 'unknown' };
  return { state: 'unknown', exit: proc.status };
}

const results = selected.map((id) => ({ id, time: new Date().toISOString(), ...status(id) }));
write(path.join(root, 'status.json'), results);
for (const row of results) console.log(JSON.stringify(row));
if (!results.every((r) => r.state === 'signed-in')) process.exitCode = 1;
