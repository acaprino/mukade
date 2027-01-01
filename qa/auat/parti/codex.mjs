#!/usr/bin/env node
// Only the read-only command used by the inventory. No account or network.
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as poll } from 'node:timers/promises';

if (process.argv.slice(2, 5).join(' ') !== 'plugin list --json') process.exit(1);
const file = name => path.join(process.env.CODEX_HOME, name);
const inventory = fs.readFileSync(file('inventario.json'), 'utf8');
fs.writeFileSync(file('richiesta'), '');
if (fs.existsSync(file('attendi'))) {
  // A failed or interrupted case must not strand the child process.
  const deadline = performance.now() + 15_000;
  while (fs.existsSync(file('attendi')) && performance.now() < deadline) await poll(40);
  fs.writeFileSync(file('risposta'), '');
}
process.stdout.write(inventory);
