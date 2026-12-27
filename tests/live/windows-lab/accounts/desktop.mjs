// Drive the WebView2 window in the released desktop, never a browser preview.
import fs from 'node:fs';
import path from 'node:path';
import net from 'node:net';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { setTimeout as wait } from 'node:timers/promises';
import { options, ids, root, env, harnesses, exe, write } from './profiles.mjs';

import { collection, measure } from './load.mjs';
const load = options.folders ? collection(Number(options.folders)) : null;
if (options.frontend && !load && !options.projectWindow) throw Error('Use --frontend only with an isolated folder or project window test');
const port = Number(options.port);
if (!Number.isInteger(port) || port < 1024 || port > 65535) throw Error('Invalid port');
await new Promise((ok, fail) => {
  const probe = net.createServer();
  probe.on('error', fail).listen(port, '127.0.0.1', () => probe.close(ok));
});
const start = performance.now(),
  elapsed = () => Math.round(performance.now() - start);
const app = spawn(path.join(path.dirname(exe), 'mukade-ui.exe'), [], {
  cwd: root,
  env: {
    ...env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-address=127.0.0.1 --remote-debugging-port=' + port,
    WEBVIEW2_USER_DATA_FOLDER: path.join(root, 'WebView'),
  },
  stdio: 'ignore',
});
const until = async (test, ms = 12000) => {
  const deadline = elapsed() + ms;
  do {
    const ok = await test();
    if (ok) return ok;
    await wait(35);
  } while (elapsed() < deadline);
  throw Error('timeout');
};
const result = { sessions: [] };
let ws;
try {
  const page = await until(async () => {
    try {
      return (await (await fetch('http://127.0.0.1:' + port + '/json/list')).json()).find(
        (p) => p.type === 'page' && new URL(p.url).hostname === 'tauri.localhost',
      );
    } catch {
      return false;
    }
  }, 45000);
  ws = new WebSocket(page.webSocketDebuggerUrl);
  let seq = 0;
  const pending = new Map();
  let serve;
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id) pending.get(m.id)?.(m);
    if (m.method === 'Fetch.requestPaused') serve(m.params);
  };
  await new Promise((ok, fail) => {
    ws.onopen = ok;
    ws.onerror = fail;
  });
  function call(method, params = {}) {
    return new Promise((ok, fail) => {
      const id = ++seq;
      const timer = setTimeout(() => {
        pending.delete(id);
        fail(Error('WebView2 timed out'));
      }, 18000);
      pending.set(id, (m) => {
        clearTimeout(timer);
        pending.delete(id);
        m.error ? fail(Error(method)) : ok(m.result);
      });
      ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async function ev(expression) {
    const res = await call('Runtime.evaluate', { expression, returnByValue: true });
    if (res.exceptionDetails) throw Error('page read failed');
    return res.result.value;
  }
  const body = () => ev("document.body?.innerText||''");
  if (options.frontend) {
    // A trusted build of these sources in the isolated lab only. Leave the packaged
    // HTML, IPC, CSS and search model alone. Do not write to the installed program.
    const dir = fs.realpathSync(options.frontend);
    const html = fs.readFileSync(path.join(dir, 'index.html'), 'utf8');
    const entry = html.match(/<script[^>]+src="\/assets\/([\w.-]+\.js)"/)?.[1];
    if (!entry) throw Error('No Vite entry point');
    const old = await until(() => ev('document.querySelector(\'script[type="module"][src]\')?.src'));
    const url = new URL(old);
    if (url.hostname !== 'tauri.localhost' || !url.pathname.startsWith('/assets/')) throw Error('Unexpected origin');
    let replaced = false;
    serve = ({ requestId, request }) => {
      const dest = new URL(request.url);
      const name = request.url === old ? entry : path.posix.basename(dest.pathname);
      const file = path.join(dir, 'assets', name);
      if (dest.origin !== url.origin || !/^[\w.-]+\.js$/.test(name) || !fs.existsSync(file)) {
        void call('Fetch.continueRequest', { requestId });
        return;
      }
      const js = fs.readFileSync(file);
      if (request.url === old) {
        result.frontendSha256 = createHash('sha256').update(js).digest('hex');
        replaced = true;
      }
      void call('Fetch.fulfillRequest', {
        requestId, responseCode: 200, body: js.toString('base64'),
        responseHeaders: [{ name: 'Content-Type', value: 'text/javascript' }, { name: 'Cache-Control', value: 'no-store' }],
      });
    };
    await call('Fetch.enable', { patterns: [{ urlPattern: url.origin + '/assets/*.js' }] });
    await call('Page.reload', { ignoreCache: true });
    await until(() => replaced, 30000);
  }
  async function click(name) {
    const [x, y] = await until(
      () =>
        ev(
          `(()=>{const n=${JSON.stringify(name)};const b=[...document.querySelectorAll('button')].find(e=>e.getBoundingClientRect().width&&[e.getAttribute('aria-label'),e.title,e.innerText?.trim(),e.innerText?.split('\\n')[0]].includes(n));if(!b)return null;b.scrollIntoView({block:'nearest'});const r=b.getBoundingClientRect();return [Math.floor(r.x+r.width/2),Math.floor(r.y+r.height/2)]})()`,
        ),
      3500,
    );
    for (const type of ['mousePressed', 'mouseReleased'])
      await call('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
  }
  const capture = async (id) => {
    const r = await call('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(path.join(root, id + '.png'), Buffer.from(r.data, 'base64'));
  };
  if (options.pluginProbe) await until(async () => (await body()).includes('Plugins'), 50000);
  else await until(() => ev("!!document.querySelector('[role=treeitem]')"), 50000);
  result.firstRowMs = elapsed();
  await ev(
    "window.qaLong=[];new PerformanceObserver(l=>l.getEntries().forEach(e=>window.qaLong.push(Math.round(e.duration)))).observe({type:'longtask',buffered:true})",
  );
  if (options.pluginProbe) {
    await options.pluginProbe({ click, until, body, ev, capture, elapsed, wait });
  } else if (load) {
    await click('Pi');
    await measure(load, ev, call, until, wait);
    result.load = load;
    console.log(JSON.stringify(load));
    await capture('load-' + load.folders);
  }
  for (const id of load || options.pluginProbe ? [] : ids) {
    const label = harnesses[id][0];
    const sample = fs.existsSync(path.join(root, id + '.fixture'));
    const rec = { id, source: sample ? 'fixture' : 'test profile', stage: 'select', ok: false };
    try {
      const t = elapsed();
      await click(label);
      await until(async () => {
        const text = await body();
        return text.includes(label + ' ·') && text.includes('Overview');
      }, 10000);
      rec.selectMs = elapsed() - t;
      await click('Overview');
      await wait(170);
      rec.stage = 'conversation';
      const open = elapsed();
      await click('Conversation');
      await until(async () => {
        const text = await body();
        return (
          text.includes('Last 50 turns') &&
          (sample
            ? /You:|Assistant:|Tool result:/.test(text)
            : text.includes('MUKADEQA') && text.includes('107') && text.includes(id + '. No tools'))
        );
      }, 18000);
      rec.openMs = elapsed() - open;
      await wait(350);
      await capture(id);
      rec.stage = 'raw';
      const raw = elapsed();
      await click('Raw');
      await until(() =>
        ev("!!document.querySelector('[aria-label=\"Native records\"]') && document.body.innerText.includes('{')"),
      );
      rec.rawMs = elapsed() - raw;
      rec.ok = true;
    } catch (e) {
      rec.failure = e.message;
      await capture('failed-' + id).catch(() => {});
    }
    result.sessions.push(rec);
    console.log(JSON.stringify(rec));
    write(path.join(root, 'desktop.json'), result);
  }
  result.longestTaskMs = await ev('Math.max(0,...window.qaLong)');
  write(path.join(root, load ? 'load-' + load.folders + '.json' : 'desktop.json'), result);
  if (result.sessions.some((s) => !s.ok)) process.exitCode = 1;
  await click('Close');
} finally {
  ws?.close();
  if (app.exitCode === null) {
    await Promise.race([new Promise((r) => app.once('exit', r)), wait(4500)]);
    if (app.exitCode === null) app.kill();
  }
}
