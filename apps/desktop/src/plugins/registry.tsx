import * as React from 'react';
import { invoke } from '../api.ts';
import { message } from './format.ts';
import type { Snapshot, Transport } from './types.ts';

interface RegistryApi {
  snapshot: Snapshot | null;
  request: Transport;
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
  const value = React.useMemo(() => ({ snapshot, request, adopt, reload, error }), [snapshot, request, adopt, reload, error]);
  return <RegistryContext.Provider value={value}>{children}</RegistryContext.Provider>;
}

export function useRegistry(): RegistryApi {
  const state = React.useContext(RegistryContext);
  if (!state) throw new Error('Missing plugin registry');
  return state;
}
