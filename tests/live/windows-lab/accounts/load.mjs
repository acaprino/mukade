// Fixed session count while changing folder count, then the 2,000 x 2,000 case.
// No model is contacted. Only writes to a new collection in the lab.
import fs from 'node:fs';
import path from 'node:path';
import { randomUUID } from 'node:crypto';
import { env, root, work, write, run } from './profiles.mjs';

export function collection(folders) {
  if (![10, 250, 500, 1000, 2000].includes(folders)) throw Error('Use 10, 250, 500, 1000 or 2000 folders');
  const count = Math.max(1000, folders);
  const batch = path.join(root, 'load-' + folders);
  const dir = path.join(batch, 'sessions');
  const marker = path.join(batch, 'complete.txt');
  if (fs.existsSync(dir) && !fs.existsSync(marker)) throw Error('Incomplete collection. Choose a new --run');
  env.PI_CODING_AGENT_DIR = batch;
  if (!fs.existsSync(marker)) {
    for (let i = 0; i < count; i++) {
      const id = randomUUID();
      const cwd = path.join(work, 'project-' + String(i % folders).padStart(4, '0'));
      const stamp = Date.UTC(2026, 0, 1) - i * 120000;
      const time = (n) => new Date(stamp + n * 350).toISOString();
      const filename = path.join(
        dir,
        '--' + cwd.replace(/[:\\/]+/g, '-') + '--',
        time(0).replace(/[:.]/g, '-') + '_' + id + '.jsonl',
      );
      const message = (n, role, text) => ({
        type: 'message',
        id: String(n).padStart(8, '0'),
        parentId: String(n - 1).padStart(8, '0'),
        timestamp: time(n),
        message: { role, content: [{ type: 'text', text }], timestamp: stamp + n * 350 },
      });
      const rows = [
        { type: 'session', version: 3, id, timestamp: time(0), cwd },
        {
          type: 'model_change',
          id: '00000001',
          parentId: null,
          timestamp: time(1),
          provider: 'test',
          modelId: 'offline',
        },
        {
          type: 'thinking_level_change',
          id: '00000002',
          parentId: '00000001',
          timestamp: time(2),
          thinkingLevel: 'off',
        },
        message(3, 'system', 'Offline regression test'),
        message(4, 'user', 'Case ' + String(i).padStart(4, '0') + ' CSV export'),
        message(5, 'assistant', '107'),
      ];
      write(filename, rows.map((r) => JSON.stringify(r)).join('\n') + '\n');
    }
    write(marker, String(count));
  }
  const read = run(['list', 'pi']);
  if (read.code !== 0 || read.out.trim().split(/\r?\n/).length !== count) throw Error('Wrong Pi session count');
  return { folders, count, listMs: read.ms, clicks: [] };
}

export async function measure(test, ev, call, until, wait) {
  await until(() => ev("document.body.innerText.includes('Case 0000')"), 50000);
  await wait(600);
  for (const index of [1, 2, 3]) {
    const coords = await ev(
      `(()=>{const row=[...document.querySelectorAll('[role=treeitem]')].find(r=>r.innerText.includes('Case ${String(index).padStart(4, '0')}'));if(!row)return null;row.scrollIntoView({block:'nearest'});const r=row.getBoundingClientRect();window.qaTarget=row.dataset.value;return [Math.floor(r.x+r.width/2),Math.floor(r.y+r.height/2)]})()`,
    );
    if (!coords) throw Error('Expected Pi row is missing');
    await ev('window.qaFrame=null;window.qaStart=performance.now()');
    const [x, y] = coords;
    for (const type of ['mousePressed', 'mouseReleased'])
      await call('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    const selectedMs = await until(() =>
      ev(
        `(()=>{const r=[...document.querySelectorAll('[role=treeitem]')].find(e=>e.dataset.value===window.qaTarget); if(r?.getAttribute('aria-selected')!=='true')return false;requestAnimationFrame(()=>requestAnimationFrame(()=>window.qaFrame=performance.now()-window.qaStart));return Math.round(performance.now()-window.qaStart)})()`,
      ),
    );
    const twoFramesMs = await until(() => ev('Math.round(window.qaFrame)'));
    test.clicks.push({ index, selectedMs, twoFramesMs });
    await wait(600);
  }
}
