// Isolated Windows profiles for the signed-in, read-back and desktop checks.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

export const { values: options } = parseArgs({
  options: {
    lab: { type: 'string' },
    'mukade-dir': { type: 'string' },
    'connector-exe': { type: 'string' },
    run: { type: 'string', default: 'qa' },
    only: { type: 'string' },
    live: { type: 'boolean' },
    bridge: { type: 'string' },
    native: { type: 'boolean' },
    port: { type: 'string', default: '19561' },
    verify: { type: 'string' },
    folders: { type: 'string' },
    frontend: { type: 'string' },
    titles: { type: 'boolean' },
    before: { type: 'string' },
    after: { type: 'string' },
    zen: { type: 'string' },
    copilot: { type: 'boolean' },
    'codex-switch': { type: 'boolean' },
    oneshot: { type: 'boolean' },
    resume: { type: 'boolean' },
    'codex-readonly': { type: 'boolean' },
  },
});
if (!options.lab || !/^[A-Za-z0-9_-]+$/.test(options.run))
  throw Error('Use --lab <dedicated test directory> [--run <name>]');
if (options['connector-exe'] && (!options.run.startsWith('conn-') || options.live || options.native || options.bridge))
  throw Error('A connector executable needs an isolated conn- profile');
export const lab = fs.realpathSync(options.lab);
export const appDir = fs.realpathSync(options['mukade-dir'] || path.join(lab, 'Mukade'));
if (!fs.existsSync(path.join(appDir, 'mukade.exe'))) throw Error('Missing mukade.exe in ' + appDir);
const labCatalog = JSON.parse(fs.readFileSync(new URL('./lab-harnesses.json', import.meta.url), 'utf8'));
export const harnesses = Object.fromEntries(
  labCatalog.harnesses.map((h) => [h.id, [h.display, h.store_env, h.store_path, h.exe_env, h.lab_bin]]),
);
export const ids = options.only?.split(',') ?? Object.keys(harnesses);
if (!ids.length || ids.some((id) => !Object.hasOwn(harnesses, id))) throw Error('Unknown harness');
export const root = path.join(lab, 'runs', options.run);
export const home = path.join(root, 'home'),
  work = path.join(root, 'work'),
  exe = options['connector-exe'] ? fs.realpathSync(options['connector-exe']) : path.join(appDir, 'mukade.exe');
export function findMockModel() {
  for (const candidate of [
    new URL('./mock-model.mjs', import.meta.url),
    new URL('../../mock-model.mjs', import.meta.url),
    pathToFileURL(path.join(lab, 'src', 'tests', 'live', 'mock-model.mjs')),
  ]) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw Error('Missing mock-model.mjs (checked script folder, tests/live, and <lab>/src/tests/live)');
}
export const mkdir = (p) => fs.mkdirSync(p, { recursive: true });
export const write = (file, data) => {
  mkdir(path.dirname(file));
  fs.writeFileSync(file, typeof data === 'string' ? data : JSON.stringify(data, null, 2));
};
export const env = Object.fromEntries(
  Object.entries(process.env).filter(([k]) =>
    /^(systemroot|windir|comspec|path|pathext|os|processor_architecture|number_of_processors|programfiles(\(x86\))?|programdata|public|username|computername|systemdrive|allusersprofile|commonprogramfiles|psmodulepath|programw6432|userdomain)$/i.test(
      k,
    ),
  ),
);
Object.assign(env, {
  HOME: home,
  USERPROFILE: home,
  APPDATA: path.join(home, 'AppData', 'Roaming'),
  LOCALAPPDATA: path.join(home, 'AppData', 'Local'),
  TMP: path.join(root, 'tmp'),
  TEMP: path.join(root, 'tmp'),
  MUKADE_DATA_DIR: path.join(root, 'data'),
  XDG_DATA_HOME: path.join(home, 'share'),
  XDG_CONFIG_HOME: path.join(home, 'config'),
  XDG_STATE_HOME: path.join(home, 'state'),
  XDG_CACHE_HOME: path.join(home, 'cache'),
  DISABLE_TELEMETRY: '1',
  DISABLE_AUTOUPDATER: '1',
  DISABLE_ERROR_REPORTING: '1',
  CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1',
  PI_OFFLINE: '1',
  PI_SKIP_VERSION_CHECK: '1',
  PI_TELEMETRY: '0',
  HERMES_DISABLE_LAZY_INSTALLS: '1',
  OPENCODE_DISABLE_AUTOUPDATE: 'true',
  DO_NOT_TRACK: '1',
  NO_UPDATE_NOTIFIER: '1',
  NO_COLOR: '1',
  PYTHONUTF8: '1',
  GIT_TERMINAL_PROMPT: '0',
});
for (const p of [
  home,
  work,
  env.APPDATA,
  env.LOCALAPPDATA,
  env.TEMP,
  env.MUKADE_DATA_DIR,
  env.XDG_DATA_HOME,
  env.XDG_CONFIG_HOME,
  env.XDG_STATE_HOME,
  env.XDG_CACHE_HOME,
])
  mkdir(p);
for (const [id, [, store, relative, variable, bin]] of Object.entries(harnesses)) {
  env[store] = path.join(home, relative);
  mkdir(id === 'opencode' ? path.dirname(env[store]) : env[store]);
  if (fs.existsSync(path.join(lab, bin))) env[variable] = path.join(lab, bin);
}
export function run(args, timeout = 90000, extra = {}) {
  const t = performance.now();
  const p = spawnSync(exe, args, {
    cwd: work,
    env: { ...env, ...extra },
    encoding: 'utf8',
    timeout,
    windowsHide: true,
    maxBuffer: 16000000,
  });
  const out = p.stdout || '';
  let json;
  try {
    json = JSON.parse(out);
  } catch {}
  return {
    code: p.status,
    ms: Math.round(performance.now() - t),
    out,
    json,
    err: (p.error?.code || json?.error?.message || p.stderr || '').trim(),
  };
}
export const lines = (out) =>
  out
    .trim()
    .split(/\r?\n/)
    .filter(Boolean)
    .map((s) => JSON.parse(s));
export function read(id, session, expected) {
  const listing = run(['list', id]);
  if (listing.code !== 0) return { stage: 'list', ok: false, ms: listing.ms };
  const rows = lines(listing.out);
  const row = session ? rows.find((r) => r.id === session) : rows.find((r) => !r.unreadable);
  if (!row) return { stage: 'id', ok: false, count: rows.length, ms: listing.ms };
  const dump = run(['dump', id, row.id]);
  const data = JSON.stringify(dump.json?.messages ?? []);
  const ok =
    dump.code === 0 &&
    dump.json?.messages?.length > 0 &&
    (!expected || expected.every((marker) => data.includes(marker)));
  return {
    stage: 'dump',
    ok: !!ok,
    count: rows.length,
    listMs: listing.ms,
    readMs: dump.ms,
    messages: dump.json?.messages?.length ?? 0,
    hasTitle: !!row.title,
  };
}
