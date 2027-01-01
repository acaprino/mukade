import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

export const outside = ['documents', 'pdf', 'spreadsheets', 'presentations', 'template-creator'];
const windows = process.platform === 'win32';
const write = (file, value) => fs.writeFileSync(file, JSON.stringify(value));

// Mukade resolves the npm launcher to Node and the package's entry itself.
function launcher(root) {
  const pkg = path.join(root, 'node_modules/@openai/codex');
  const entry = path.join(pkg, 'bin/codex.js');
  fs.mkdirSync(path.dirname(entry), { recursive: true });
  write(path.join(pkg, 'package.json'), { name: '@openai/codex', type: 'module', bin: { codex: 'bin/codex.js' } });
  fs.copyFileSync(new URL('./codex.mjs', import.meta.url), entry);
  if (!windows) {
    fs.chmodSync(entry, 0o755);
    return entry;
  }
  const shim = path.join(root, 'codex.cmd');
  fs.writeFileSync(shim, '@"%~dp0node.exe" "%~dp0node_modules/@openai/codex/bin/codex.js" %*\r\n');
  const node = path.join(root, 'node.exe');
  if (!fs.existsSync(node)) fs.copyFileSync(process.execPath, node);
  return shim;
}

/** A new data folder per attempt. Only the installed client is simulated.
 * The release's CLI populates the inventory before the window opens. */
export async function prepare(s, Stop) {
  const data = fs.mkdtempSync(path.join(s.root, 'plugin-'));
  const codex = path.join(data, 'codex');
  const targets = [{ id: 'codex', name: 'Codex CLI', harness: 'codex', enabled: true, root: codex, executable: launcher(path.join(s.root, 'npm')) }];
  for (const id of ['pi-a', 'pi-b', 'pi-c']) {
    const root = path.join(data, id);
    fs.mkdirSync(root);
    targets.push({ id, name: id, harness: 'pi', enabled: true, root, executable: '' });
  }
  function plugin(folder, name) {
    fs.mkdirSync(path.join(folder, '.codex-plugin'), { recursive: true });
    write(path.join(folder, '.codex-plugin/plugin.json'), { name, version: '1' });
    return folder;
  }
  const plugins = Array.from({ length: 29 }, (_, i) => {
    const name = 'prova-' + (i + 1);
    return { id: name, name, source: plugin(path.join(data, name), name), policy: 'head', targets: [], distributions: [] };
  });
  const installed = outside.map(name => {
    plugin(path.join(codex, 'plugins/cache/local', name, '1'), name);
    return { pluginId: name + '@local', name, marketplaceName: 'local', version: '1', enabled: true };
  });
  write(path.join(codex, 'inventario.json'), { installed });
  fs.mkdirSync(path.join(data, 'plugins'));
  s.pluginData = name => path.join(data, 'plugins', name);
  write(s.pluginData('registry.json'), { schema: 1, revision: 0, plugins, targets, settings: { auto_sync: false } });
  s.signal = name => path.join(codex, name);
  const cli = path.join(s.folder, path.dirname(s.app.exe), windows ? 'mukade-plugin-cli.exe' : 'mukade-plugin-cli');
  const env = { ...s.env, MUKADE_DATA_DIR: data };
  const scan = JSON.parse(execFileSync(cli, ['scan'], { env, windowsHide: true, timeout: 30_000 }));
  const found = scan.inventory.find(row => row.target_id === 'codex');
  if (!found?.complete || found.plugins.length !== outside.length || !fs.existsSync(s.signal('richiesta'))) {
    throw new Stop('INVENTARIO_CODEX_INCOMPLETO');
  }
  fs.unlinkSync(s.signal('richiesta'));
  s.envBeforePlugins ??= s.env;
  s.env = env;
  await s.restart();
}
