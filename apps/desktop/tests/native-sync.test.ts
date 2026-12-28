import test from 'node:test';
import assert from 'node:assert/strict';
import { syncOpenedProject } from '../src/plugins/native-sync.ts';
import type { NativeEnrollment, NativeTicket, Transport } from '../src/plugins/types.ts';

test('background sync joins duplicate opens and reports a stale archive independently of its replacement', async () => {
  const waiting = new Set<string>();
  const ticket = (digest: string): NativeTicket => ({ id: 'demo', revision: { file: 'demo.mp', digest } });
  const results: NativeEnrollment[] = [];
  const counts: number[] = [];
  const calls: string[] = [];
  const pending = [Promise.withResolvers<NativeEnrollment>(), Promise.withResolvers<NativeEnrollment>()];
  const request: Transport = <T>(action: string, input?: Record<string, unknown>) => {
    assert.equal(action, 'sync_project');
    calls.push((input as NativeTicket).revision.digest);
    return pending[calls.length - 1].promise as Promise<T>;
  };
  const open = (id: string) => syncOpenedProject(waiting, ticket(id), request, n => counts.push(n), r => results.push(r));
  open('a');
  open('a');
  open('b');
  assert.deepEqual(calls, ['a', 'b']);
  assert.deepEqual(counts, [1, 2]);
  assert.deepEqual(results, []);
  pending[0].reject(new Error('File changed'));
  await Promise.resolve();
  assert.deepEqual(results, [{ error: 'File changed' }]);
  const complete = { plugins: 3, skills: 2, workflows: 1, applied: 3, warnings: [] };
  pending[1].resolve(complete);
  await Promise.resolve();
  assert.deepEqual(results, [{ error: 'File changed' }, complete]);
  assert.deepEqual(counts, [1, 2, 1, 0]);
  assert.equal(waiting.size, 0);
});
