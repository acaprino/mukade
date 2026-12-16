import type { Snapshot, Transport } from './types.ts';

/** A refused source check may have recorded a source error and advanced the revision. */
export async function resolvePlugin(request: Transport, id: string, onRefused: (snapshot: Snapshot) => void): Promise<Snapshot> {
  try { return await request<Snapshot>('resolve', { id }); }
  catch (e) {
    try { onRefused(await request<Snapshot>('snapshot')); }
    catch { /* Keep the source error when the registry cannot be refreshed. */ }
    throw e;
  }
}

/** Never replay a stale edit on top of a different plugin list. */
export function registryWrite(request: Transport, revision: number, action: string, payload: Record<string, unknown>): Promise<Snapshot> {
  return request<Snapshot>(action, { ...payload, revision });
}
