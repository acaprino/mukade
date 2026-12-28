// Use the same isolated data root as local-inference, and a single local model reply.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { run, env, work, exe } from './profiles.mjs';

export async function roomCheck(id, prompt, record, measure) {
  const cmd = (...args) => run(['chat', ...args], 10000);
  const started = cmd('start');
  const timeout = started.err === 'ETIMEDOUT';
  record('room-start', started, started.code === 0 && !timeout, { timeout });
  if (started.code !== 0) {
    if (timeout) cmd('stop');
    return;
  }
  try {
    const room = cmd('open', '--name', 'qa-local', '--json');
    const rid = room.json?.room_id;
    record('room-open', room, room.code === 0 && rid);
    if (!rid) return;
    const join = cmd('join', '--room-id', rid, '--harness', 'pi', '--name', 'planner', '--role', 'lead', '--json');
    const handle = join.json?.member_handle;
    record('room-join', join, join.code === 0 && handle);
    if (!handle) return;
    const start = performance.now();
    const c = spawn(
      exe,
      [
        'chat',
        'remote',
        'local',
        '--room',
        'qa-local',
        '--name',
        'critic',
        '--role',
        'peer',
        '--max-replies',
        '1',
        '--listen',
        '15',
      ],
      { cwd: work, env, timeout: 105000, windowsHide: true },
    );
    const close = once(c, 'close');
    c.stdin.end();
    c.stderr.resume();
    const events = [];
    let sent,
      joined = false,
      delivered = false,
      done = false;
    for await (const line of createInterface({ input: c.stdout, crlfDelay: Infinity })) {
      let x;
      try {
        x = JSON.parse(line);
      } catch {
        continue;
      }
      events.push(x.status);
      if (x.status === 'joined' && !sent && x.model === id && x.room_id === rid) {
        joined = true;
        sent = cmd(
          'send',
          '--room-id',
          rid,
          '--member-handle',
          handle,
          '--recipients',
          'critic',
          '--text',
          prompt,
          '--json',
        );
      }
      if (x.status === 'replied') delivered = !!sent?.json?.event_id && x.answered?.includes(sent.json.event_id);
      if (x.status === 'done') done = x.replies === 1;
    }
    const [code] = await close;
    const ms = Math.round(performance.now() - start);
    const back = cmd('read', '--room-id', rid, '--member-handle', handle, '--json');
    const { wire, answer } = measure();
    const contains = (s) =>
      typeof s === 'string'
        ? !!answer && s.includes(answer)
        : !!s && typeof s === 'object' && Object.values(s).some(contains);
    const readback = back.code === 0 && contains(back.json);
    record(
      'room-reply',
      { ms, code },
      code === 0 && joined && delivered && done && readback && wire.status === 200,
      {
        events,
        joined,
        sent: sent?.code === 0,
        delivered,
        done,
        readback,
        readExit: back.code,
        wire,
        exactLime: answer === 'LIME',
      },
    );
  } finally {
    const stopped = cmd('stop');
    record('room-stop', stopped, stopped.code === 0);
  }
}
