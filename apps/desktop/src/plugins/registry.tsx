import * as React from 'react';
import { api, invoke } from '../api.ts';
import { message } from './format.ts';
import { syncOpenedProject } from './native-sync.ts';
import type { NativeEnrollment, NativeTicket, Snapshot, Transport } from './types.ts';

interface RegistryApi {
  snapshot: Snapshot | null;
  request: Transport;
  nativeCount: number;
  syncNative(ticket: NativeTicket, finished: (result: NativeEnrollment) => void): void;
  adopt(next: Snapshot): void;
  reload(): Promise<void>;
  error: string | null;
}

const RegistryContext = React.createContext<RegistryApi | null>(null);

export function RegistryProvider({ children }: { children: React.ReactNode }) {
  const [snapshot, setSnapshot] = React.useState<Snapshot | null>(null);
  const [error, setError] = React.useState<string | null>(null);
  // A queued edit still carries the revision the person saw. The service
  // refuses a stale write, even if a different client changed the list.
  const tail = React.useRef(Promise.resolve());
  const request: Transport = React.useCallback(<T,>(action: string, payload: Record<string, unknown> = {}) => {
    if (action === 'pick_file' || action === 'pick_folder') {
      return api.pick(action === 'pick_file' ? 'project' : 'folder').then(path => ({ path }) as T);
    }
    // A known project may already be syncing. Its deferred open reads the
    // listed path without waiting for the profile writer.
    if (action === 'open_project' && payload.defer_native === true && payload.expected_id) {
      return invoke<T>('plugins', { action, payload });
    }
    // A long simulation must never hold up cancellation, job status or another view.
    if (['jobs', 'cancel_job', 'simulate', 'cancel_simulation', 'models', 'project', 'projects', 'project_updates', 'mcp_status', 'env_present'].includes(action)) {
      return invoke<T>('plugins', { action, payload });
    }
    const next = tail.current.then(() => invoke<T>('plugins', { action, payload }));
    tail.current = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  }, []);
  const adopt = React.useCallback((next: Snapshot) => {
    setSnapshot(old => (old && old.registry.revision > next.registry.revision ? old : next));
    setError(null);
  }, []);
  const reload = React.useCallback(async () => {
    try {
      adopt(await request<Snapshot>('snapshot'));
    } catch (e) {
      setError(message(e));
    }
  }, [adopt, request]);
  React.useEffect(() => {
    void reload();
  }, [reload]);
  const pending = React.useRef(new Set<string>());
  const [nativeCount, setNativeCount] = React.useState(0);
  const syncNative = React.useCallback((ticket: NativeTicket, finished: (result: NativeEnrollment) => void) => {
    syncOpenedProject(pending.current, ticket, request, setNativeCount, result => {
      finished(result);
      void reload();
    });
  }, [request, reload]);
  const value = React.useMemo(() => ({ snapshot, request, adopt, reload, error, nativeCount, syncNative }), [snapshot, request, adopt, reload, error, nativeCount, syncNative]);
  return <RegistryContext.Provider value={value}>{children}</RegistryContext.Provider>;
}

export function useRegistry(): RegistryApi {
  const state = React.useContext(RegistryContext);
  if (!state) throw new Error('Missing plugin registry');
  return state;
}
