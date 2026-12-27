import { message } from './format.ts';
import type { NativeEnrollment, NativeTicket, Transport } from './types.ts';

/** Deduplicate only identical in-flight opens. A replacement at the same path has
 * a different digest or companion manifests and gets its own queued check. */
export function syncOpenedProject(
  pending: Set<string>, ticket: NativeTicket, request: Transport,
  status: (count: number) => void, finished: (result: NativeEnrollment) => void,
): void {
  const key = JSON.stringify(ticket);
  if (pending.has(key)) return;
  pending.add(key);
  status(pending.size);
  void (async () => {
    let result: NativeEnrollment;
    try {
      result = await request<NativeEnrollment>('sync_project', ticket);
    } catch (error) {
      result = { error: message(error) };
    } finally {
      pending.delete(key);
      status(pending.size);
    }
    finished(result);
  })();
}
