// The packaged Windows apps in their real WebView2 window. Run it under processes.py, whose Job Object holds the
// app, its CLI, the harnesses it starts and the WebView2 engine, and fails the run when any of them outlives it:
//   python tests/live/processes.py node tests/live/desktop.mjs --app mukade --release <folder of the portable zip>
// For Muro, --opencode <opencode.exe> also makes a project with OpenCode against the local mock model (mock-model.mjs):
// the dialog's words before the run, the task the model receives, the window while the run is held, Cancel, and a
// run that fails.
// A temporary profile stands in for the person's: home, AppData, temp, WebView2's data folder and the app's own data
// folder. The files Tauri keeps in the real Roaming folder (it asks Windows for the known folder, not the
// environment) are copied before and put back byte for byte after. A fake harness on PATH holds a scan open.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, openSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { chromium } from 'playwright-core';
import { startMock } from './mock-model.mjs';

const { values: opts } = parseArgs({
  options: {
    app: { type: 'string' },
    release: { type: 'string' },
    port: { type: 'string', default: '9351' },
    report: { type: 'string' },
    keep: { type: 'boolean', default: false },
    opencode: { type: 'string' },
  },
});
if (process.platform !== 'win32') throw new Error('desktop.mjs drives the Windows packages');
const release = resolve(opts.release ?? '');
const port = Number(opts.port);
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const now = () => performance.now();

// What each app is, and how a person makes it read its harnesses again.
// Mukade's Harnesses page reads the copies of the harnesses from the harness finder (`finder`, the vago beside the
// window): it was Vago's own window (vago-ui.exe) before Vago came into Mukade.
const APPS = {
  mukade: {
    exe: 'mukade-ui.exe', cli: 'mukade.exe', cliVar: 'MUKADE_CLI', dataVar: 'MUKADE_DATA_DIR', id: 'dev.mukade.desktop', tray: false,
    views: ['Harnesses', 'Sessions'], retry: 'Retry',
    finder: { cli: 'vago.exe', cliVar: 'VAGO_CLI', listCall: 'finder_list' },
  },
  muro: {
    exe: 'Muro.exe', cli: null, dataVar: 'MURO_DATA_DIR', id: 'dev.muro.registry', tray: true,
    views: ['Projects'], retry: 'Try again',
  },
};
const app = APPS[opts.app];
if (!app) throw new Error(`--app is one of ${Object.keys(APPS).join(', ')}`);
const exe = join(release, app.exe);
assert.ok(existsSync(exe), `${exe} is not there`);

const root = mkdtempSync(join(tmpdir(), `suite-desktop-${opts.app}-`));
const dir = (...parts) => { const p = join(root, ...parts); mkdirSync(p, { recursive: true }); return p; };
const home = dir('home');
const paths = {
  roaming: dir('home', 'AppData', 'Roaming'), local: dir('home', 'AppData', 'Local'), temp: dir('tmp'),
  webview: dir('webview'), data: dir('data'), bin: dir('bin'), fake: dir('fake'),
};
const hold = join(root, 'hold');
const mockLog = join(root, 'mock.jsonl');
const mockHold = join(root, 'mock-hold');
const fakeLog = join(root, 'fake.log');
const results = { app: opts.app, release, root, steps: [], timings: {}, versions: {} };
const step = (name, detail) => { results.steps.push(detail ? { name, ...detail } : { name }); console.log(`PASS  ${name}${detail ? ' ' + JSON.stringify(detail) : ''}`); };

// A harness that answers --version only once the hold is lifted: a slow scan, held as long as the test needs.
writeFileSync(join(paths.fake, 'claude.cmd'), [
  '@echo off',
  'if /i not "%~1"=="--version" (echo {} & exit /b 0)',
  '>>"%SUITE_FAKE_LOG%" echo start',
  ':wait',
  'if exist "%SUITE_FAKE_HOLD%" (ping -n 2 127.0.0.1 >nul & goto wait)',
  '>>"%SUITE_FAKE_LOG%" echo done',
  'echo 2.1.999 (Claude Code)',
  '',
].join('\r\n'));

// A proxy for the CLI's curl: it holds every request open, or lets it through to the real host.
const proxy = { mode: 'hold', connects: 0, held: new Set(), log: [] };
const proxyServer = net.createServer((socket) => {
  socket.on('error', () => undefined);
  socket.once('data', (head) => {
    proxy.connects += 1;
    const target = /^CONNECT ([^:\s]+):(\d+)/.exec(head.toString());
    const opened = Date.now();
    const entry = { request: head.toString().split('\r\n')[0], mode: proxy.mode };
    proxy.log.push(entry);
    socket.on('close', () => { entry.openMs = Date.now() - opened; });
    if (proxy.mode === 'hold' || !target) {
      proxy.held.add(socket);
      socket.on('close', () => proxy.held.delete(socket));
      return;
    }
    const upstream = net.connect(Number(target[2]), target[1], () => {
      socket.write('HTTP/1.1 200 Connection Established\r\n\r\n');
      upstream.pipe(socket);
      socket.pipe(upstream);
    });
    upstream.on('error', () => socket.destroy());
  });
});
await new Promise((done) => proxyServer.listen(0, '127.0.0.1', done));
const proxyUrl = `http://127.0.0.1:${proxyServer.address().port}`;

const system = new Set(['systemroot', 'systemdrive', 'windir', 'comspec', 'pathext', 'os', 'processor_architecture',
  'processor_identifier', 'number_of_processors', 'programfiles', 'programfiles(x86)', 'programw6432', 'programdata',
  'commonprogramfiles', 'commonprogramfiles(x86)', 'allusersprofile', 'public', 'computername', 'username', 'userdomain']);
const profile = process.env.USERPROFILE.toLowerCase();
const systemPath = (process.env.PATH ?? process.env.Path).split(';').filter((p) => p && !p.toLowerCase().startsWith(profile));
const env = {
  ...Object.fromEntries(Object.entries(process.env).filter(([k]) => system.has(k.toLowerCase()) || k === 'SUITE_LIVE_COMMAND')),
  PATH: [paths.fake, ...systemPath].join(';'),
  USERPROFILE: home, HOME: home, APPDATA: paths.roaming, LOCALAPPDATA: paths.local, TEMP: paths.temp, TMP: paths.temp,
  WEBVIEW2_USER_DATA_FOLDER: paths.webview,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
  SUITE_FAKE_HOLD: hold, SUITE_FAKE_LOG: fakeLog,
  HTTPS_PROXY: proxyUrl, https_proxy: proxyUrl,
};
if (app.dataVar) env[app.dataVar] = paths.data;
if (opts.app === 'muro') env.MURO_AUTOSTART_NAME = `MuroSuite${process.pid}`;
// OpenCode on the profile's PATH, configured for the mock model in the profile's own config folder.
let mock;
if (opts.opencode) {
  writeFileSync(mockLog, '');
  mock = await startMock(mockLog, { hold: mockHold });
  const config = dir('xdg', 'config', 'opencode');
  writeFileSync(join(config, 'opencode.json'), JSON.stringify({ model: 'mock/mock-model', autoupdate: false, share: 'disabled',
    provider: { mock: { npm: '@ai-sdk/openai-compatible', name: 'mock', options: { baseURL: `${mock.url}/v1`, apiKey: 'mock-key' },
      models: { 'mock-model': { name: 'mock-model' } } } } }));
  Object.assign(env, { PATH: `${resolve(opts.opencode, '..')};${env.PATH}`, XDG_CONFIG_HOME: dir('xdg', 'config'),
    XDG_DATA_HOME: dir('xdg', 'data'), XDG_STATE_HOME: dir('xdg', 'state'), XDG_CACHE_HOME: dir('xdg', 'cache'), OPENCODE_DISABLE_AUTOUPDATE: '1' });
}
const cli = app.cli && join(paths.bin, app.cli);
if (cli) env[app.cliVar] = cli;
const installCli = () => copyFileSync(join(release, app.cli), cli);
const breakCli = () => writeFileSync(cli, 'not a program');
// The finder the window runs once per request, from the same temporary folder.
const finderCli = app.finder && join(paths.bin, app.finder.cli);
if (finderCli) env[app.finder.cliVar] = finderCli;
const installFinder = () => copyFileSync(join(release, app.finder.cli), finderCli);
const breakFinder = () => writeFileSync(finderCli, 'not a program');

// The person's own files of this app in the known Roaming folder, kept aside and put back.
const personal = join(process.env.APPDATA, app.id);
const backup = dir('backup');
const digest = (folder) => !existsSync(folder) ? {} : Object.fromEntries(readdirSync(folder, { recursive: true })
  .filter((f) => statSync(join(folder, f)).isFile())
  .map((f) => [f, createHash('sha256').update(readFileSync(join(folder, f))).digest('hex')]));
const before = digest(personal);
const ownFiles = Object.keys(before).length && opts.app !== 'muro';
if (ownFiles) cpSync(personal, join(backup, app.id), { recursive: true });

function processes() {
  const out = execFileSync('powershell', ['-NoProfile', '-Command',
    'Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath,CommandLine | ConvertTo-Json -Compress'],
  { encoding: 'utf8', maxBuffer: 64 << 20 });
  return JSON.parse(out);
}
// This run's processes: the programs of the release folder or of the temporary root, and every process whose
// command line names the temporary root (WebView2 on its data folder, the fake harness).
function ours() {
  // A program of the release runs from its folder; the runner's own command line may name that folder too (as may
  // the shells that started it), so only the program's path counts for it. The temporary root is this run's alone.
  const exe = release.toLowerCase(), temp = root.toLowerCase();
  return processes().filter((p) => p.ProcessId !== process.pid
    && ((p.ExecutablePath ?? '').toLowerCase().startsWith(exe) || `${p.ExecutablePath ?? ''} ${p.CommandLine ?? ''}`.toLowerCase().includes(temp)))
    .map((p) => ({ pid: p.ProcessId, name: p.Name }));
}
async function gone(seconds) {
  const end = Date.now() + seconds * 1000;
  let left = ours();
  while (left.length && Date.now() < end) { await pause(250); left = ours(); }
  return left;
}

// The processes started, at any depth, by the app.
function descendants(root) {
  const all = processes();
  const found = [];
  let parents = new Set([root]);
  while (parents.size) {
    const next = all.filter((p) => parents.has(p.ParentProcessId) && p.ProcessId !== root);
    found.push(...next.map((p) => ({ pid: p.ProcessId, name: p.Name })));
    parents = new Set(next.map((p) => p.ProcessId));
  }
  return found;
}

let browser, page, child;
const fakeStarts = () => (existsSync(fakeLog) ? readFileSync(fakeLog, 'utf8').split(/\r?\n/).filter((l) => l === 'start').length : 0);
const waitFor = async (what, check, seconds = 15) => {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) { const value = await check(); if (value) return value; await pause(100); }
  throw new Error(`timed out waiting for ${what}`);
};

async function launch() {
  // What the app writes to stderr is kept in the temporary root, to say why a window went away.
  child = spawn(exe, [], { env, stdio: ['ignore', 'ignore', openSync(join(root, 'app-stderr.log'), 'a')], cwd: root });
  child.exitCodeSeen = null;
  child.on('exit', (code) => { child.exitCodeSeen = code; });
  let last;
  for (let i = 0; i < 80 && !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 5000 }); } catch (error) { last = error; await pause(250); }
  }
  if (!browser) throw new Error(`the debugging port did not open (app exit ${child.exitCodeSeen}, engines ${JSON.stringify(ours())}): ${String(last).slice(0, 200)}`);
  page = await waitFor('the page', () => browser.contexts()[0]?.pages().find((p) => /tauri\.localhost/.test(p.url())), 20);
  page.setDefaultTimeout(15000);
  await page.waitForSelector('[data-window-control="close"]', { state: 'attached' });
  await measureKeys();
}
// How long a key takes to reach the screen: from the event to the second frame after it.
async function measureKeys() {
  await page.evaluate(() => {
    window.__latency = [];
    document.addEventListener('keydown', (event) => {
      const t0 = event.timeStamp;
      requestAnimationFrame(() => requestAnimationFrame(() => window.__latency.push(performance.now() - t0)));
    }, true);
  });
}
const button = (name) => page.getByRole('button', { name, exact: true }).first();
const calls = (name) => page.evaluate((n) => performance.getEntriesByType('resource')
  .filter((e) => e.name.includes('ipc.localhost') && decodeURIComponent(new URL(e.name).pathname.slice(1)) === n)
  .map((e) => ({ status: e.responseStatus, ms: Math.round(e.duration) })), name);
async function palette(command, { held = false } = {}) {
  await page.keyboard.press('Control+k');
  const input = page.getByRole('dialog').getByRole('combobox').or(page.getByRole('dialog').getByRole('textbox')).first();
  await input.waitFor();
  await input.fill(command);
  await page.keyboard.press('Enter');
  // A command that waits keeps its progress in its row; Esc puts the palette away and the command goes on.
  if (held) await page.getByText(/Running|running/).first().waitFor({ timeout: 5000 }).catch(() => undefined);
  const pressed = now();
  if (held) await page.keyboard.press('Escape');
  await page.getByRole('dialog').waitFor({ state: 'hidden', timeout: held ? 1000 : 15000 });
  return Math.round(now() - pressed);
}

// While a scan is held: the palette opens, takes keys, and another view opens; each measured.
async function responsive(label) {
  const t = {};
  let start = now();
  await page.keyboard.press('Control+k');
  const dialog = page.getByRole('dialog');
  await dialog.waitFor();
  t.paletteOpenMs = Math.round(now() - start);
  const input = dialog.getByRole('combobox').or(dialog.getByRole('textbox')).first();
  await input.fill('');
  start = now();
  await input.pressSequentially('settings', { delay: 30 });
  assert.equal(await input.inputValue(), 'settings');
  t.typingMs = Math.round(now() - start);
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
  const other = app.views[1] ?? app.views[0];
  start = now();
  await button(other).click();
  await page.getByRole('heading', { name: other, exact: true }).first().waitFor();
  t.viewMs = Math.round(now() - start);
  await button(app.views[0]).click();
  const latency = await page.evaluate(() => window.__latency.splice(0));
  t.keyToFrameMaxMs = Math.round(Math.max(...latency));
  t.keyToFrameMedianMs = Math.round(latency.sort((a, b) => a - b)[Math.floor(latency.length / 2)]);
  assert.ok(t.paletteOpenMs < 1000 && t.viewMs < 1500 && t.keyToFrameMaxMs < 250, `${label}: the window stalled ${JSON.stringify(t)}`);
  results.timings[label] = t;
  return t;
}

async function quit(how) {
  if (how === 'close') await page.click('[data-window-control="close"]').catch(() => undefined);
  await browser?.close().catch(() => undefined);
  browser = page = undefined;
  await waitFor(`${app.exe} to end`, () => child.exitCodeSeen !== null, 30);
  const left = [...await gone(15), ...descendants(child.pid)];
  assert.deepEqual(left, [], `processes left after ${how}: ${JSON.stringify(left)}`);
  return child.exitCodeSeen;
}

// The harness finder on the Harnesses page: a broken vago is said there and Retry recovers; an update check held by
// the network leaves the window answering, times out at curl's 10 s, is said, and ends every process it started; with
// the network back it succeeds; a close during a held check ends everything.
async function finder() {
  const { listCall } = app.finder;
  breakFinder();
  await launch();
  results.versions.finder = execFileSync(join(release, app.finder.cli), ['--version'], { env, encoding: 'utf8' }).trim();
  await button('Harnesses').click();
  const broken = page.getByText('The harness finder (vago) could not list the copies on this computer').first();
  await broken.waitFor({ timeout: 30000 });
  step('a broken vago is said on the Harnesses page');
  installFinder();
  await button(app.retry).click();
  await broken.waitFor({ state: 'hidden', timeout: 30000 });
  const copies = page.getByText(/^Copies on this computer · [1-9]/).first();
  await copies.waitFor({ timeout: 30000 });
  step('Retry recovers once vago is back, and the copies are listed', { calls: await calls(listCall) });

  // The button is the page's own (not a command of the palette); it waits while a reading of the copies runs.
  const check = async () => {
    const ready = page.getByRole('button', { name: 'Check for updates', exact: true, disabled: false }).first();
    await ready.waitFor({ timeout: 70000 });
    await ready.click();
  };
  const asked = proxy.connects;
  const t0 = Date.now();
  await check();
  await waitFor('the update request to reach the proxy', () => proxy.connects > asked, 20);
  assert.ok(proxy.held.size > 0, 'the requests were no longer held when the window was tried');
  step('an update check is held open by the network', { heldConnections: proxy.held.size });
  await responsive('held update check');
  // A feed that cannot be read is said in a notice; a vago that the window had to end, in the page's note.
  const failed = page.getByText(/Updates not checked|release feed of .+ could not be read|could not list the copies/).first();
  await failed.waitFor({ timeout: 70000 });
  const waited = Math.round((Date.now() - t0) / 1000);
  const said = await failed.textContent();
  const log = proxy.log.splice(0);
  assert.ok(waited >= 9, `the held check ended after ${waited} s, before curl's 10 s: "${said}" ${JSON.stringify(log)}`);
  const finderProcesses = () => descendants(child.pid).filter((p) => /^(vago|curl)\.exe$/i.test(p.name));
  const leftover = await waitFor('the timed-out requests to end', () => (finderProcesses().length === 0 ? [] : null), 15)
    .catch(() => finderProcesses());
  assert.deepEqual(leftover, [], `the timed-out check left ${JSON.stringify(leftover)}`);
  step('the held check times out, is said, and its processes are ended', { seconds: waited, said, requests: log });

  proxy.mode = 'tunnel';
  await check();
  const ok = page.getByText(/Every harness found is up to date|\d+ updates? available/).first();
  await ok.waitFor({ timeout: 70000 });
  const answered = await ok.textContent();
  assert.ok(!/not checked|could not/i.test(answered), answered);
  step('the next check, with the network back, succeeds', { said: answered, requests: proxy.log.splice(0) });

  proxy.mode = 'hold';
  const again = proxy.connects;
  await check();
  await waitFor('a second held check', () => proxy.connects > again, 20);
  step('closing the window during a held update check ends Mukade, vago and everything they started', { exitCode: await quit('close') });
}

async function mukade() {
  installFinder();
  // Started with a command line that is not a program: the window says so, and Retry finds the real one.
  breakCli();
  await launch();
  await page.getByText("Mukade's command line is not available").first().waitFor({ timeout: 30000 });
  step('a broken command line is said in the window');
  installCli();
  await button(app.retry).click();
  await page.getByText("Mukade's command line is not available").first().waitFor({ state: 'hidden', timeout: 30000 });
  step('Retry recovers once the command line is back');

  writeFileSync(hold, '');
  const before = fakeStarts();
  await button('Harnesses').click();
  await waitFor('the held harness check', () => fakeStarts() > before, 30);
  step('a harness check is held open by a slow harness');
  step('the window answers while it is held', await responsive('held check'));
  // The check gives up on a harness that never answers, ends it, and lists it without a version.
  const t0 = Date.now();
  const fake = await waitFor('the held harness to be ended', () => {
    const left = descendants(child.pid).filter((p) => /^(cmd|ping)\.exe$/i.test(p.name));
    return left.length === 0 ? [] : null;
  }, 45).catch(() => descendants(child.pid).filter((p) => /^(cmd|ping)\.exe$/i.test(p.name)));
  const waited = Math.round((Date.now() - t0) / 1000);
  assert.deepEqual(fake, [], `the held harness was not ended within 45 s: ${JSON.stringify(fake)}`);
  await page.getByText('Claude Code').first().waitFor();
  step('a harness that never answers is cut off, listed, and ended', { seconds: waited });
  await responsive('after timeout');

  await palette('Reload stores', { held: true });
  step('stores reload with the harness still held');
  const code = await quit('close');
  rmSync(hold, { force: true });
  step('closing the window during a reload ends Mukade and everything it started', { exitCode: code });

  await launch();
  await button('Harnesses').click();
  await page.getByText('Claude Code').first().waitFor({ timeout: 30000 });
  step('a second start lists the harness');
  step('a normal close ends Mukade', { exitCode: await quit('close') });
  await finder();
}

async function muro() {
  // A registry that cannot be read: Muro says why in a message box, and ends when it is read.
  writeFileSync(join(paths.data, 'registry.json'), '{ not json');
  child = spawn(exe, [], { env, stdio: ['ignore', 'ignore', 'pipe'], cwd: root });
  child.exitCodeSeen = null;
  let said = '';
  child.stderr.on('data', (chunk) => { said += chunk; });
  child.on('exit', (code) => { child.exitCodeSeen = code; });
  // Muro also shows these words in a message box of Windows (class #32770, seen when started by hand) and ends once
  // it is answered. Under the test runner the box closed by itself within seconds, so the check reads the words Muro
  // writes to stderr and its exit code.
  await waitFor('Muro to end', () => child.exitCodeSeen !== null, 120);
  assert.equal(child.exitCodeSeen, 1);
  assert.match(said, /Muro could not start/);
  assert.match(said, /registry\.json/);
  const left = await gone(15);
  assert.deepEqual(left, [], `processes left after the refused start: ${JSON.stringify(left)}`);
  step('an unreadable registry is said, and Muro ends with nothing left', { said: said.trim().split(/\r?\n/).slice(0, 3).join(' | '), exitCode: 1 });

  rmSync(join(paths.data, 'registry.json'));
  await launch();
  await button(app.views[0]).waitFor();
  step('started again with the registry whole, Muro opens its window');
  step('the window answers', await responsive('idle'));
  // Close goes to the notification area by default; with close_to_tray off it ends Muro.
  const invoke = (command, payload) => page.evaluate(([c, p]) => window.__TAURI_INTERNALS__.invoke(c, p), [command, payload]);
  const { revision, settings } = await invoke('request', { action: 'status', payload: {} });
  await invoke('request', { action: 'settings', payload: { revision, settings: { ...settings, close_to_tray: false } } });
  if (opts.opencode) await muroProject(invoke);
  step('a normal close ends Muro', { exitCode: await quit('close') });
}

// A project made with OpenCode, which holds no dollar budget (ADR-0046 of Muro), against the mock model.
async function muroProject(invoke) {
  // OpenCode is one of the person's harnesses (Sync → Add harness), so Settings offer it as the coding agent.
  const status = await invoke('request', { action: 'status', payload: {} });
  await invoke('request', { action: 'save_target', payload: { revision: status.revision, target: { id: 'oc', harness: 'opencode',
    name: 'OpenCode', root: dir('xdg', 'config', 'opencode'), executable: opts.opencode, exclusive: true, enabled: true } } });
  await page.reload();
  await page.waitForSelector('[data-window-control="close"]', { state: 'attached' });
  await measureKeys();
  await button('Settings').click();
  const agent = page.getByRole('combobox', { name: 'Coding agent' });
  await agent.click();
  await page.getByRole('option', { name: 'OpenCode', exact: true }).click();
  await waitFor('OpenCode to be saved', async () => (await invoke('request', { action: 'status', payload: {} })).settings.ai.harness === 'opencode', 15);
  const model = page.getByLabel('Agent model');
  await model.fill('mock/mock-model');
  await model.press('Enter');
  await waitFor('the model to be saved', async () => (await invoke('request', { action: 'status', payload: {} })).settings.ai.harness_model === 'mock/mock-model', 15);
  await agent.filter({ hasText: 'OpenCode' }).waitFor();
  step('Settings name OpenCode as the coding agent');

  const input = dir('input', 'demo-skill');
  writeFileSync(join(input, 'SKILL.md'), '---\nname: demo-skill\ndescription: A demo skill for the test.\n---\nSay hello.\n');
  const folder = dir('projects');
  const make = async (slug) => {
    await button('Projects').click();
    await page.getByRole('button', { name: /New project/ }).first().click();
    const dialog = page.getByRole('dialog');
    await dialog.waitFor();
    const note = dialog.getByText(/Muro cannot hold OpenCode to a dollar budget/).first();
    await note.waitFor();
    assert.equal(await dialog.getByLabel('Maximum budget (USD)').count(), 0, 'no budget field for an agent that holds none');
    const submit = dialog.getByRole('button', { name: 'Create project · no dollar limit' });
    await submit.waitFor();
    await dialog.getByLabel('Name', { exact: true }).fill(`Demo ${slug}`);
    await dialog.getByLabel('Plugin id').fill(slug);
    await dialog.getByLabel('Author').fill('Suite');
    await dialog.getByLabel('Save in folder').fill(folder);
    await dialog.getByLabel('Inputs').fill(input);
    const said = await note.textContent();
    await submit.click();
    await dialog.waitFor({ state: 'hidden', timeout: 20000 });
    return said;
  };
  const task = () => readFileSync(mockLog, 'utf8').split(/\r?\n/).filter(Boolean).map((l) => JSON.parse(l))
    .find((r) => r.method === 'POST' && JSON.stringify(r.body).includes('This is a new project'));
  const jobs = async () => (await invoke('request', { action: 'jobs', payload: {} })) ?? [];
  const job = async (slug) => (await jobs()).find((j) => j.project_id === slug);

  writeFileSync(mockHold, '');
  const said = await make('demo-held');
  step('the dialog says before the run that no dollar limit holds OpenCode', { said: said.trim() });
  const asked = await waitFor('the task to reach the model', task, 180);
  const text = JSON.stringify(asked.body);
  assert.ok(text.includes('demo-held') && text.includes('demo-skill'), 'the task names the project and its input');
  for (const canary of ['CANARY']) assert.ok(!text.includes(canary));
  const started = await job('demo-held');
  assert.equal(started.budget_usd ?? null, null, 'the run records no budget');
  step('the model receives the task with the project and its input', { bytes: asked.bytes, phase: started.phase });
  step('the window answers while the run is held', await responsive('held project run'));
  await button('Projects').click();
  const t0 = now();
  await button('Cancel').click();
  await waitFor('the run to be cancelled', async () => (await job('demo-held'))?.status === 'cancelled', 60);
  const cancelMs = Math.round(now() - t0);
  const agents = () => processes().filter((p) => /opencode/i.test(p.Name ?? '') && (p.ExecutablePath ?? '').toLowerCase() === opts.opencode.toLowerCase());
  const left = await waitFor('OpenCode to end', () => (agents().length === 0 ? [] : null), 20).catch(() => agents());
  assert.deepEqual(left, [], 'Cancel left OpenCode running');
  await page.getByText('Cancelled').first().waitFor();
  step('Cancel stops the held run and OpenCode with it', { cancelMs });

  rmSync(mockHold);
  await make('demo-fails');
  const ended = await waitFor('the run to end', async () => {
    const j = await job('demo-fails');
    return j && j.status !== 'running' ? j : null;
  }, 300);
  assert.equal(ended.status, 'failed', JSON.stringify(ended));
  await page.getByText('Failed').first().waitFor();
  step('a run whose work cannot be built fails and says why', { message: String(ended.message).slice(0, 300) });
}

try {
  const engine = (await import('node:child_process')).execFileSync('reg', ['query',
    'HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', '/v', 'pv'], { encoding: 'utf8' });
  results.versions.webview2 = engine.match(/pv\s+REG_SZ\s+(\S+)/)?.[1];
  results.versions.windows = execFileSync('powershell', ['-NoProfile', '-Command',
    "$v = Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; \"$($v.DisplayVersion) build $($v.CurrentBuild).$($v.UBR)\""], { encoding: 'utf8' }).trim();
  results.versions.app = basename(release);
  const baseline = ours();
  assert.deepEqual(baseline, [], `processes of this release are already running: ${JSON.stringify(baseline)}`);
  if (opts.app === 'mukade') await mukade();
  else if (opts.app === 'muro') await muro();
  else throw new Error(`${opts.app}: not written yet`);
  results.status = 'passed';
} catch (error) {
  results.status = 'failed';
  results.error = String(error?.stack ?? error);
  results.appExit = child?.exitCodeSeen ?? null;
  await page?.screenshot({ path: join(root, 'failure.png') }).catch(() => undefined);
  console.log(`FAIL  ${error?.message ?? error}`);
  process.exitCode = 1;
} finally {
  await browser?.close().catch(() => undefined);
  if (child && child.exitCodeSeen === null) child.kill();
  // The engine was told where to keep its data: it must be the temporary folder, never the person's.
  results.webviewInTemp = readdirSync(paths.webview).length > 0 || existsSync(join(paths.data, 'webview', 'EBWebView'));
  if (ownFiles) {
    rmSync(personal, { recursive: true, force: true });
    cpSync(join(backup, app.id), personal, { recursive: true });
  }
  const after = digest(personal);
  results.personalRestored = JSON.stringify(after) === JSON.stringify(before);
  if (!results.personalRestored) { process.exitCode = 1; console.log('FAIL  the personal files of the app differ after the run'); }
  if (opts.report) writeFileSync(opts.report, JSON.stringify(results, null, 2));
  console.log(JSON.stringify({ status: results.status, timings: results.timings, versions: results.versions, webviewInTemp: results.webviewInTemp, personalRestored: results.personalRestored }));
  proxyServer.close();
  for (const socket of proxy.held) socket.destroy();
  await mock?.close();
  const left = await gone(20);
  if (left.length) { results.left = left; process.exitCode = 1; console.log(`FAIL  left at the end: ${JSON.stringify(left)}`); }
  if (!opts.keep) {
    try { rmSync(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 }); }
    catch (error) { console.log(`note: ${root} not removed (${error.code})`); }
  }
}
