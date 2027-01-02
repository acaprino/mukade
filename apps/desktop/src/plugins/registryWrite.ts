import { message, samePath } from './format.ts';
import { adoptionRow, listing, unlisted } from './model.ts';
import type { InstalledPlugin, Plan, Snapshot, Target, Transport } from './types.ts';

/** Discovery only reads Vago. A long sync must not keep Add a harness waiting for the writer. */
export function registryTransport(send: Transport): Transport {
  let tail = Promise.resolve();
  return <T>(action: string, payload: Record<string, unknown> = {}) => {
    if (action === 'discover' || (action === 'open_project' && payload.defer_native === true && payload.expected_id) ||
        ['jobs', 'cancel_job', 'simulate', 'cancel_simulation', 'models', 'project', 'projects', 'project_updates', 'mcp_status', 'env_present'].includes(action)) {
      return send<T>(action, payload);
    }
    const next = tail.then(() => send<T>(action, payload));
    tail = next.then(() => undefined, () => undefined);
    return next;
  };
}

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

const staleRevision = 'Registry revision changed; refresh before saving';

export async function addHarness(request: Transport, shown: Snapshot, target: Target, refresh: (snapshot: Snapshot) => void): Promise<Snapshot> {
  const save = (revision: number) => registryWrite(request, revision, 'save_target', { target });
  try { return await save(shown.registry.revision); }
  catch (error) {
    if (message(error) !== staleRevision) throw error;
    const current = await request<Snapshot>('snapshot');
    refresh(current);
    if (current.registry.revision <= shown.registry.revision) throw error;
    if (current.registry.targets.some(t => t.id === target.id || samePath(t.root, target.root))) {
      throw new Error('This profile is already in your list. Review the refreshed list.');
    }
    return save(current.registry.revision);
  }
}

/** A queued addition can land just after a sync advanced the revision. Only a
 * definite revision refusal permits a new request, and only for the same
 * unowned installation on the same profile with the same proposed owner. */
export async function addInstalled(request: Transport, shown: Snapshot, plan: Plan | null,
  target: Target, installed: InstalledPlugin, refresh: (snapshot: Snapshot) => void): Promise<Snapshot> {
  const owner = adoptionRow(shown, target, installed, plan);
  const proposal = listing(installed, target, shown.registry.revision, owner);
  try {
    return await request<Snapshot>('save_plugin', proposal);
  } catch (error) {
    if (message(error) !== staleRevision) throw error;
    const current = await request<Snapshot>('snapshot');
    refresh(current);
    const checked = current.sync.plan ?? null;
    const matches = unlisted(current, checked).filter(item =>
      item.target.id === target.id && item.plugin.id === installed.id);
    const next = matches[0];
    if (current.registry.revision <= shown.registry.revision || matches.length !== 1 ||
        JSON.stringify(next.target) !== JSON.stringify(target) ||
        JSON.stringify(next.plugin) !== JSON.stringify(installed) ||
        JSON.stringify(adoptionRow(current, next.target, next.plugin, checked)) !== JSON.stringify(owner) ||
        (!owner && current.registry.plugins.some(row => row.id === proposal.plugin.id))) {
      throw new Error('The installation or its proposed owner changed during sync. Review the refreshed list before adding it.');
    }
    return request<Snapshot>('save_plugin', { ...proposal, revision: current.registry.revision });
  }
}
