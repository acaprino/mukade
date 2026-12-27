// Click through a listed collection twice, with a real update between opens.
import fs from 'node:fs';
import path from 'node:path';
import { options, lab, root, write } from './profiles.mjs';
import { target, edit, call, inventory, assert, finish, verdict } from './plugin-lab.mjs';
import { fixture, digest } from './project-fixture.mjs';

let stage = 'prepare';
const evidence = { steps: [] };
const save = () => write(path.join(root, 'project-window.json'), evidence);
try {
  const { file, newer } = fixture('collection');
  evidence.serviceSha256 = digest(path.join(lab, 'Mukade/mukade-plugin-cli.exe'));
  edit('save_target', { target });
  edit('settings', { auto_sync: false, watch_local: false });
  assert(!inventory().length, 'Expected empty inventory');
  const row = call('open_project', { path: file, defer_native: true });
  assert(row.native_pending && !inventory().length, 'This test requires a deferred open');
  const name = row.project?.name || row.plugin?.name || row.id;
  options.projectWindow = true;
  options.pluginProbe = async ({ click, until, body, elapsed, capture }) => {
    const waitFor = (text) => until(async () => (await body()).includes(text), 30000);
    const syncing = 'Syncing project plugins in the background';
    try {
      stage = 'projects';
      await click('Plugins');
      await waitFor('Projects');
      await click('Projects');
      await waitFor(name);
      for (const version of ['0.1.0', '0.2.0']) {
        stage = 'click-' + version;
        if (version === '0.2.0') fs.copyFileSync(newer, file);
        const t = elapsed();
        await click(name);
        stage = 'detail-' + version;
        await until(async () => {
          const text = await body();
          return text.includes('All projects') && text.includes(version) && !text.includes('Reading the project');
        }, 60000);
        const item = { version, visibleMs: elapsed() - t, backgroundVisible: (await body()).includes(syncing) };
        evidence.steps.push(item);
        save();
        await capture('project-' + version);
        stage = 'inventory-' + version;
        await until(async () => !(await body()).includes(syncing), 1200000);
        item.completedMs = elapsed() - t;
        const plugins = inventory();
        assert(plugins.length === 3 && plugins.every(p => p.managed && p.version === version), 'Wrong inventory');
        assert(item.backgroundVisible, 'No background activity visible at detail');
        item.verified = true;
        verdict(stage, 'PASS', JSON.stringify(item));
        save();
        if (version === '0.1.0') {
          await click('All projects');
          await waitFor('Open project file');
        }
      }
    } catch (e) {
      write(path.join(root, 'failure.txt'), (await body()).slice(0, 1500));
      throw e;
    }
  };
  await import('./desktop.mjs');
  evidence.frontendSha256 = JSON.parse(fs.readFileSync(path.join(root, 'desktop.json'))).frontendSha256;
  evidence.passed = true;
  save();
} catch (e) {
  verdict(stage, 'FAIL', e.message);
} finally {
  finish();
}
