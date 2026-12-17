// Smoke checks of the staged binaries on the hosted Windows runner. The
// package entries are local fixtures. No vendor install, login or network.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

export async function checkWindowsProfiles(exe) {
  const base = 'D:\\Mukade Test';
  mkdirSync(base, { recursive: true });
  const home = realpathSync.native(mkdtempSync(join(base, 'Release (È) 日本語-')));
  const folder = (...parts) => {
    const path = join(home, ...parts);
    mkdirSync(path, { recursive: true });
    return path;
  };
  const pi = folder('profile');
  const env = {
    ...process.env, HOME: home, USERPROFILE: home, LOCALAPPDATA: folder('local'), APPDATA: folder('roaming'),
    TEMP: folder('tmp'), TMP: folder('tmp'), MUKADE_DATA_DIR: folder('mukade'),
    VAGO_PORTABLES_FILE: join(home, 'vago', 'portables.json'), PI_CODING_AGENT_DIR: pi,
    CODEX_HOME: folder('default-codex'), CLAUDE_CONFIG_DIR: folder('default-claude'),
    XDG_CONFIG_HOME: folder('config'), XDG_DATA_HOME: folder('data'), XDG_STATE_HOME: folder('state'),
    XDG_CACHE_HOME: folder('cache'), npm_config_prefix: folder('npm'),
  };
  const options = { cwd: home, encoding: 'utf8', env, timeout: 60_000 };
  const read = path => readFileSync(path, 'utf8');
  const write = (path, data) => writeFileSync(path, JSON.stringify(data));
  const plugins = (action, data = {}) => JSON.parse(execFileSync(exe('mukade'), ['plugins', action, '--input', '-'],
    { ...options, input: JSON.stringify(data) }));
  try {
    for (const [harness, bin, pkg, entry, key, answer] of [
      ['codex', 'codex', '@openai/codex', 'bin/codex.js', 'CODEX_HOME', { installed: [] }],
      ['claude-code', 'claude', '@anthropic-ai/claude-code', 'cli.js', 'CLAUDE_CONFIG_DIR', []],
    ]) {
      const prefix = env.npm_config_prefix;
      const module = folder('npm', 'node_modules', pkg);
      const script = join(module, entry);
      mkdirSync(dirname(script), { recursive: true });
      write(join(module, 'package.json'), { name: pkg, version: '1.0.0', bin: { [bin]: entry } });
      writeFileSync(script, "require('node:fs').writeFileSync(require('node:path').join(process.env[" + JSON.stringify(key) +
        "], 'inventory-probe'), process.argv.slice(2).join(' ')); console.log(JSON.stringify(" + JSON.stringify(answer) + "));");
      const executable = join(prefix, bin + '.cmd');
      writeFileSync(executable, '@echo off\r\nnode "%~dp0\\node_modules\\' + pkg + '\\' + entry + '" %*\r\n');
      const root = folder(harness);
      const target = { id: bin, name: bin, harness, root, executable, enabled: true };
      plugins('save_target', { revision: plugins('registry').revision, target });
      const observed = plugins('scan').inventory.find(i => i.target_id === bin);
      assert.equal(observed.complete, true, observed.error);
      assert.match(read(join(root, 'inventory-probe')), /^plugin list --json/);
      console.log('ok  npm fixture inventory in the selected ' + harness + ' profile');
    }

    // Reproduce a registry saved before the portable id existed, with a
    // real 1.0.0 install. Do not edit the registry or receipts to upgrade it.
    for (const [harness, file, field] of [['pi', 'settings.json', 'packages'], ['opencode', 'opencode.json', 'plugins']]) {
      const first = folder(harness + ' A');
      const second = join(home, harness + ' B');
      const sub = harness === 'pi' ? 'home' : 'home/config/opencode';
      const root = folder(harness + ' A', sub);
      const source = folder(harness + '-source');
      const manifest = join(source, 'package.json');
      const publish = version => write(manifest, { name: harness + '-fixture', version, [harness]: {} });
      const bin = harness + '.exe';
      writeFileSync(join(first, bin), 'unused by the configuration adapter');
      const target = { id: harness, name: harness, harness, root, executable: join(first, bin), enabled: true };
      publish('1.0.0');
      const saved = plugins('save_target', { revision: plugins('registry').revision, target });
      plugins('save_plugin', { revision: saved.registry.revision, plugin: {
        id: harness, name: harness, policy: 'head', source, targets: [harness], distributions: [],
      } });
      assert.equal(plugins('sync_now').applied, 1);
      const before = JSON.parse(read(join(root, file)))[field];
      assert.equal(before.length, 1);
      renameSync(first, second);
      const id = harness.padEnd(32, 'x');
      writeFileSync(join(folder(harness + ' B', '.vago'), 'id'), id);
      write(join(folder('vago', 'managed'), id), { folder: first, harness });
      write(join(second, 'vago-portable.json'), {
        schema: 'vago.portable/1', harness, name: harness, home: 'home', program: { source: 'npm', current: '1.0.0' },
      });
      const moved = { ...target, root: join(second, sub), executable: join(second, bin) };
      plugins('save_target', { revision: plugins('registry').revision, target: moved });
      publish('2.0.0');
      const { plan } = plugins('check');
      assert.deepEqual(plan.operations.map(op => op.kind), ['update']);
      plugins('apply', { plan_id: plan.id });
      const after = JSON.parse(read(join(moved.root, file)))[field];
      assert.equal(after.length, 1);
      assert.notEqual(after[0], before[0]);
      const inventory = plugins('scan').inventory.find(i => i.target_id === harness);
      assert.equal(inventory.plugins[0].version, '2.0.0');
      assert.equal(inventory.plugins[0].registry_id, harness);
      console.log('ok  legacy ' + harness + ' fixture: one owned entry at 2.0.0 after the move');
    }

    // Only dry runs. A refusal must name the exact helper PID. A sharing
    // violation or an unrelated validation failure cannot pass this check.
    const cache = folder('profile', 'tmp', 'extensions');
    const sentinel = join(cache, 'sentinel');
    writeFileSync(sentinel, 'keep');
    write(join(pi, 'settings.json'), {});
    const hold = join(home, 'pi.js');
    writeFileSync(hold, "process.stdout.write('ready'); setInterval(() => {}, 1000);");
    const agent = join(folder('node_modules', '@earendil-works', 'pi-coding-agent', 'dist'), 'cli.js');
    writeFileSync(agent, read(hold));
    const other = folder('profile two');
    for (const [caseName, cwd, script, profile, arg, blocked] of [
      ['cwd', cache, hold, other, '', true],
      ['quoted argument', home, hold, other, sentinel, true],
      ['same profile', home, agent, pi, '', true],
      ['different profile', home, agent, other, '', false],
      ['similar prefix and unrelated pi.js', home, hold, pi, other, false],
    ]) {
      const child = spawn(process.execPath, [script, arg], {
        cwd, env: { ...env, PI_CODING_AGENT_DIR: profile }, stdio: ['ignore', 'pipe', 'inherit'], timeout: 90_000,
      });
      const closed = once(child, 'close');
      try {
        await Promise.race([once(child.stdout, 'data'), closed.then(() => { throw new Error('helper stopped'); })]);
        for (const action of caseName === 'cwd' ? ['clean', 'reset'] : ['clean']) {
          const out = spawnSync(exe('vago'), [action, 'pi', '--dry-run', '--json'], options);
          assert.ifError(out.error);
          if (blocked) {
            assert.notEqual(out.status, 0, caseName);
            assert.ok((out.stderr + out.stdout).includes('PID ' + child.pid + ')'), caseName + ': ' + out.stderr + out.stdout);
          } else {
            assert.equal(out.status, 0, caseName + ': ' + out.stderr + out.stdout);
          }
          assert.equal(read(sentinel), 'keep');
          console.log('ok  Vago ' + action + ' process guard: ' + caseName);
        }
      } finally {
        child.kill();
        await closed;
      }
    }
  } finally {
    rmSync(home, { recursive: true, force: true, maxRetries: 3 });
  }
}
