// Checks the staged release in RELEASE_DIR (release.json "checks", run by build.mjs --ci): the three command lines
// say their name and the version the files hold, built for the release's target (and the commit, on GitHub Actions), and the small mukade hands `chat` and `endpoints`
// to the mukade-chat beside it. Every run has its own empty home and data, so no store of the machine is read or written.
// Usage: node .github/scripts/release-check.mjs (RELEASE_DIR set)
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const dir = process.env.RELEASE_DIR;
if (!dir) throw new Error('RELEASE_DIR is not set');
const windows = process.platform === 'win32';
const exe = (name) => join(dir, windows ? `${name}.exe` : name);
const version = execFileSync(process.execPath, ['.github/scripts/release.mjs', 'current'], { encoding: 'utf8' }).trim();
const target = windows ? 'x86_64-pc-windows-msvc' : 'other';
// Its long, real name: on a Windows runner the temp folder is a short name (`RUNNER~1`), which a program's canonical path never says.
const home = realpathSync.native(mkdtempSync(join(tmpdir(), 'mukade-release-check-')));
// The same folder, however it is spelled: Rust's canonical form on Windows has the `\\?\` prefix, and Windows ignores case.
const samePlace = (a, b) => {
  const plain = (p) => (windows ? p.replace(/^\\\\\?\\/, '').toLowerCase() : p);
  return plain(a) === plain(b);
};
const env = {
  ...process.env,
  HOME: home,
  USERPROFILE: home,
  LOCALAPPDATA: join(home, 'local'),
  APPDATA: join(home, 'roaming'),
  MUKADE_DATA_DIR: join(home, 'mukade'),
  VAGO_PORTABLES_FILE: join(home, 'portables.json'),
  CLAUDE_CONFIG_DIR: join(home, '.claude'),
  CODEX_HOME: join(home, '.codex'),
};
const run = (name, args) => execFileSync(exe(name), args, { encoding: 'utf8', env, cwd: home, timeout: 60_000 });
const expect = (ok, what, seen) => {
  if (!ok) throw new Error(`${what}: ${JSON.stringify(seen)}`);
  console.log(`ok  ${what}`);
};

try {
  for (const name of ['mukade', 'mukade-chat', 'vago', 'mukade-ui']) expect(existsSync(exe(name)), `${name} is in the release`, exe(name));
  for (const [program, name] of [['mukade', 'mukade'], ['mukade-chat', 'mukade-chat'], ['vago', 'vago']]) {
    const identity = JSON.parse(run(program, ['--identity']));
    expect(identity.name === name && identity.version === version && identity.target === target,
      `${program} --identity is ${name} ${version} for ${target}`, identity);
    // Mukade's two name the commit a build on GitHub Actions was made from (build.rs).
    const commit = process.env.GITHUB_SHA;
    if (commit && name !== 'vago') expect(identity.commit === commit, `${program} --identity names commit ${commit}`, identity);
  }
  const factoryHelp = run('mukade', ['factory', '--help']);
  expect(factoryHelp.includes('project') && factoryHelp.includes('harmonize'), 'Bundled factory and private Python', factoryHelp);
  // The small mukade has no chat of its own: an answer means it found mukade-chat beside it.
  const status = JSON.parse(run('mukade', ['chat', 'status']));
  expect(status.status === 'stopped' && typeof status.data_dir === 'string' && samePlace(status.data_dir, env.MUKADE_DATA_DIR), 'mukade chat status reaches mukade-chat', { ...status, expected: env.MUKADE_DATA_DIR });
  run('mukade', ['endpoints', 'list']);
  expect(true, 'mukade endpoints list reaches mukade-chat');
  const list = JSON.parse(run('vago', ['list', '--json']));
  expect(list.schema === 'vago.installations/1' && Array.isArray(list.installations), 'vago list --json', list.schema);
  if (windows && process.env.GITHUB_ACTIONS) {
    const { checkWindowsProfiles } = await import('./release-windows-profiles.mjs');
    await checkWindowsProfiles(exe);
  }
} finally {
  rmSync(home, { recursive: true, force: true });
}
