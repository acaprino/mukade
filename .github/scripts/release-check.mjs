// Checks the staged release in RELEASE_DIR (release.json "checks", run by build.mjs --ci): the command lines
// say their name and the version the files hold, built for the release's target (and the commit, on GitHub Actions), and the small mukade hands `chat` and `endpoints`
// to the mukade-chat beside it. Every run has its own empty home and data, so no store of the machine is read or written.
// Usage: node .github/scripts/release-check.mjs (RELEASE_DIR set)
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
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

// Inno writes to the user registry. Only exercise it on a disposable hosted runner.
function checkInstaller() {
  const setup = join(dir, 'installer', `Mukade-${version}-setup.exe`);
  const installed = join(home, 'Installed Mukade');
  const cli = join(installed, 'mukade.exe');
  const uninstall = join(installed, 'unins000.exe');
  const silent = ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'];
  const options = { cwd: home, env, encoding: 'utf8', timeout: 180_000 };
  const project = join(home, 'Test project');
  cpSync('factory/tests/fixtures/package', project, { recursive: true });
  execFileSync(setup, [...silent, '/NOICONS', '/NOCLOSEAPPLICATIONS', `/DIR=${installed}`], options);
  try {
    const identity = JSON.parse(execFileSync(cli, ['--identity'], options));
    expect(identity.version === version && identity.commit === process.env.GITHUB_SHA, 'Installed Mukade identity', identity);
    execFileSync(join(installed, 'muro.exe'), ['list'], options);
    execFileSync(join(installed, 'mukade-plugins.exe'), ['list'], options);
    execFileSync(join(installed, 'mukade-synthesis.exe'), ['factory', 'validate', '--manifest', join(project, 'sources.json')], options);
    for (const command of ['validate', 'harmonize']) {
      execFileSync(cli, ['factory', command, '--manifest', join(project, 'sources.json')], options);
    }
    const prompt = join(project, '.mukade', 'factory', 'harmonization', 'PROMPT.md');
    expect(existsSync(prompt), 'Installed factory validates and prepares harmonization', prompt);
  } finally {
    execFileSync(uninstall, silent, options);
  }
  expect(!existsSync(cli) && !existsSync(join(installed, 'resources', 'python', 'python.exe')),
    'Uninstall removes the installed CLI and private Python', installed);
}

try {
  const commands = ['mukade', 'mukade-chat', 'vago', 'mukade-plugin-cli', 'muro', 'mukade-plugins', 'mukade-synthesis'];
  for (const name of [...commands, 'mukade-ui']) expect(existsSync(exe(name)), `${name} is in the release`, exe(name));
  for (const name of commands) {
    const identity = JSON.parse(run(name, ['--identity']));
    expect(identity.name === name && identity.version === version && identity.target === target,
      `${name} --identity is ${name} ${version} for ${target}`, identity);
    // Mukade commands include the source commit when built on GitHub Actions.
    const commit = process.env.GITHUB_SHA;
    if (commit && name !== 'vago') expect(identity.commit === commit, `${name} --identity names commit ${commit}`, identity);
  }
  const profiles = JSON.parse(run('mukade-plugin-cli', ['registry']));
  expect(profiles.revision === JSON.parse(run('mukade', ['plugins', 'registry'])).revision, 'mukade plugins reaches the plugin CLI', profiles.revision);
  expect(profiles.revision === JSON.parse(run('mukade-plugins', ['registry'])).revision, 'mukade-plugins reads the same registry', profiles.revision);
  expect(Array.isArray(JSON.parse(run('muro', ['projects']))), 'muro reads projects');
  expect(Array.isArray(JSON.parse(run('mukade-synthesis', ['projects']))), 'Standalone synthesis reads projects');
  expect(run('mukade-synthesis', ['factory', '--help']).includes('mukade-synthesis factory'), 'Standalone synthesis reaches the bundled factory');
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
    const { checkOpenSessions, checkWindowsProfiles } = await import('./release-windows-profiles.mjs');
    await checkWindowsProfiles(exe);
    await checkOpenSessions(exe);
    if (process.env.RUNNER_ENVIRONMENT === 'github-hosted') checkInstaller();
  }
} finally {
  rmSync(home, { recursive: true, force: true });
}
