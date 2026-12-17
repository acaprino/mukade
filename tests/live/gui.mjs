// The desktop frontends on Imago and Sigrid: Mukade's sessions, Mukade's Harnesses page (Vago's window before it
// came into Mukade) and its project editor. Hold one backend request open and operate the window.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createRequire } from 'node:module';
import { promisify } from 'node:util';
import { chromium } from 'playwright-core';

const [workspace, ctl] = process.argv.slice(2);
if (!workspace || !ctl) throw new Error('Usage: node tests/live/gui.mjs SUITE_CHECKOUT_DIRECTORY MUKADE');
const command = promisify(execFile);
const temp = await mkdtemp(join(tmpdir(), 'suite-window-'));
let browser;
const results = [];
try {
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
  // `harnesses` is Mukade's Harnesses page, whose list of copies comes from vago beside the window.
  const views = {
    harnesses: { repo: 'mukade', page: 'Harnesses', action: 'Check for updates', method: 'finderList', other: 'Sessions' },
    mukade: { repo: 'mukade', page: null, action: 'Reload', method: 'installations', other: 'Harnesses' },
  };
  for (const app of ['harnesses', 'mukade', 'projects']) {
    const view = views[app];
    const directory = resolve(workspace, view?.repo ?? 'mukade');
    const require = createRequire(join(directory, 'package.json'));
    const { createServer } = await import(require.resolve('vite'));
    const server = await createServer({
      root: join(directory, 'apps/desktop'),
      configFile: join(directory, 'apps/desktop/vite.config.ts'),
      server: { host: '127.0.0.1', port: 0, strictPort: false },
      logLevel: 'error',
    });
    let page;
    try {
      page = await browser.newPage();
      page.setDefaultTimeout(5000);
      await server.listen();
      const url = server.resolvedUrls.local[0];
      if (app === 'projects') {
        // Keep the rest of the window on its development transport. The real CLI reads an isolated registry.
        await page.exposeFunction('readRegistry', async (action) => {
          assert.ok(['snapshot', 'projects', 'jobs', 'status', 'models'].includes(action));
          if (action === 'models') return { models: [] };
          const { stdout } = await command(resolve(ctl), ['plugins', action], {
            env: { ...process.env, MUKADE_DATA_DIR: temp }, timeout: 10000,
          });
          return JSON.parse(stdout);
        });
        await page.route('**/src/plugins/mock.ts*', route => route.fulfill({
          contentType: 'text/javascript',
          body: `
            let first = true;
            export async function previewPlugins(action) {
              if (!window.canRetry && action === 'snapshot') {
                if (first) {
                  first = false;
                  await new Promise(resolve => { window.releaseRequest = resolve; });
                }
                throw new Error('Temporary registry read failure');
              }
              const result = await window.readRegistry(action);
              if (action === 'snapshot') window.registryRecovered = true;
              return result;
            }`,
        }));
      }
      await page.goto(url);
      const button = (name) => page.getByRole('button', { name, exact: true }).first();
      if (app !== 'projects') {
        const { action, method } = view;
        if (view.page) await button(view.page).click();
        // The page's own first read ends before the next one is held.
        await page.getByRole('button', { name: action, exact: true, disabled: false }).first().waitFor();
        await page.evaluate(async (method) => {
          const { api } = await import('/src/api.ts');
          const real = api[method];
          let first = true;
          window.completedReads = 0;
          api[method] = async (...args) => {
            if (first) {
              first = false;
              await new Promise((resolve) => {
                window.releaseRequest = resolve;
              });
            }
            const result = await real.apply(api, args);
            window.completedReads++;
            return result;
          };
        }, method);
        await button(action).click();
      }
      await page.waitForFunction(() => typeof window.releaseRequest === 'function');
      if (app === 'projects') await button('Plugin Synthesis').click();
      const started = Date.now();
      await button('Commands').click();
      const input = page.getByRole('combobox').or(page.getByRole('textbox')).first();
      await input.fill('settings');
      assert.equal(await input.inputValue(), 'settings');
      await page.keyboard.press('Escape');
      if (app !== 'projects') {
        const { other } = view;
        await button(other).click();
        await page.getByRole('heading', { name: other, exact: true }).first().waitFor();
      }
      assert.ok(Date.now() - started < 4000, 'Navigation and keyboard input stalled during pending work');
      await page.evaluate(() => window.releaseRequest());
      if (app === 'projects') {
        await page.getByText('Temporary registry read failure').waitFor();
        await page.evaluate(() => { window.canRetry = true; });
        await button('Retry').click();
        await page.waitForFunction(() => window.registryRecovered === true);
        await page.getByText('Temporary registry read failure').waitFor({ state: 'hidden' });
        // At the minimum desktop width the stacked tab keeps the distinctive word beside Plugins.
        await page.setViewportSize({ width: 500, height: 720 });
        await button('Synthesis').waitFor();
        await page.getByRole('main', { name: 'Plugin Synthesis', exact: true }).waitFor();
        await page.getByRole('heading', { name: 'Plugin Synthesis', exact: true }).waitFor();
        await button('New project…').click();
        await page.getByLabel('Plugin id').first().waitFor();
        await page.keyboard.press('Escape');
        await button('AI settings').click();
        await page.getByRole('combobox', { name: 'Coding agent' }).waitFor();
      } else {
        await button(view.page ?? 'Sessions').click();
        await page.waitForFunction(() => window.completedReads >= 1);
        const before = await page.evaluate(() => window.completedReads);
        await button(view.action).click();
        await page.waitForFunction((previous) => window.completedReads > previous, before);
      }
      results.push(app + ' passed');
    } catch (error) {
      results.push(app + ' failed: ' + error.message);
      process.exitCode = 1;
    } finally {
      try {
        await page?.close();
      } finally {
        await server.close();
      }
    }
  }
} finally {
  try {
    await browser?.close();
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}
console.log(results.join('\n'));
