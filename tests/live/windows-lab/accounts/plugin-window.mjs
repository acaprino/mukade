// Exercise the shipping WebView2 with the same generated input as the CLI suite.
import path from 'node:path';
import { options, root, write } from './profiles.mjs';
import {
  id,
  bin,
  target,
  alpha,
  source,
  assert,
  verdict,
  edit,
  save,
  call,
  inventory,
  installed,
  finish,
} from './plugin-lab.mjs';

const times = {};
let stage = 'window.start';
async function run() {
  if (!bin) {
    verdict('client', 'BLOCKED', 'Missing executable');
    return;
  }
  edit('save_target', { target });
  assert(!inventory().length, 'Unexpected plugin before window test');
  edit('settings', { auto_sync: false, watch_local: false });
  source(alpha, '1.0.0');
  save(alpha);
  options.pluginProbe = async ({ click, until, body, capture, elapsed }) => {
    const ready = async (pattern) => until(async () => pattern.test(await body()), 60000);
    const mark = (name, t) => {
      times[name] = elapsed() - t;
      verdict(name, 'PASS', times[name] + ' ms');
      write(path.join(root, 'window-times.json'), times);
    };
    try {
      stage = 'window.open';
      const open = elapsed();
      await click('Plugins');
      await ready(/Check now/i);
      await ready(/qa-alfa/i);
      mark(stage, open);
      for (const [op, v] of [
        ['install', '1.0.0'],
        ['update', '2.0.0'],
      ]) {
        if (op === 'update') source(alpha, v);
        stage = 'window.check.' + op;
        const t = elapsed();
        await click('Check now');
        await ready(/Apply all 1 change\b/i);
        assert((await body()).includes(alpha), 'QA plugin missing');
        mark(stage, t);
        stage = 'window.' + op;
        const start = elapsed();
        await click('Apply all 1 change');
        await until(
          async () => {
            const text = await body();
            if (/Command timed out|could not apply|0 changes applied|See Activity for details/i.test(text))
              throw Error('Application reported a failed sync');
            return !/Apply all 1|Applying|Checking/.test(text) && /Up to date|In sync/i.test(text);
          },
          id === 'hermes' ? 190000 : 65000,
        );
        times[stage] = elapsed() - start;
        installed(alpha, v, inventory(call('list')));
        verdict(stage, 'PASS', times[stage] + ' ms');
        write(path.join(root, 'window-times.json'), times);
      }
      await capture('plugins');
    } catch (e) {
      write(path.join(root, 'window-state.txt'), (await body()).slice(0, 2000));
      await capture('plugins-error');
      throw e;
    }
    stage = 'window.close';
  };
  await import('./desktop.mjs');
  installed(alpha, '2.0.0');
  verdict(stage, 'PASS');
}
try {
  await run();
} catch (e) {
  verdict(stage, 'FAIL', e.message);
} finally {
  finish();
}
