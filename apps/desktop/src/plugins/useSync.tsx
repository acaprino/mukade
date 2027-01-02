// One user request runs at a time. Full plans received directly count until a fresh service
// observation replaces them. A confirmed apply dismisses its review and reports its result from any page.
import * as React from 'react';
import { listen } from '@tauri-apps/api/event';
import { inTauri, invoke } from '../api.ts';
import type { ApplyProgress, CheckResult, Plan, Review, Snapshot } from './types.ts';
import { displayedPlan, mustReview, planObservation, type CellStatus, type HeldPlan } from './model.ts';
import { message, plural } from './format.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from './registry.tsx';
import { registryWrite, resolvePlugin } from './registryWrite.ts';
import { applyRequest, appliedMessage, type Choice } from './words.ts';
import type { PiChoices } from './model.ts';

export interface ApplyOptions {
  /** `confirm` (the default) runs the removals of the plan, `skip` leaves them out and runs the rest. Only a plan with removals has a difference. */
  choice?: Choice;
  piChoices?: PiChoices;
}
export interface ReviewOptions {
  /** Plan for this harness alone: the sheet shows only its changes, and the plan is not the one the note and the table read. */
  targetId?: string;
  /** A plan someone else made (a reinstall): shown as it is, with no request, and not the one the note and the table read. */
  plan?: Plan;
  /** The plugin that plan is for alone (a reinstall of one plugin): the sheet names it. */
  pluginId?: string;
}
type ApplyScope = Pick<Review, 'target_id' | 'plugin_id' | 'reinstall'>;

export interface SyncApi {
  /** The latest whole plan for the current snapshot, including background observations. */
  plan: Plan | null;
  /** The registry revision `plan` was made for, or null with no plan. A plan counts only while the snapshot is at this revision. */
  planFor: number | null;
  /** The review sheet that is open, or null. A sheet is open exactly while this is not null. */
  review: Review | null;
  /** A check is running (resolving every source, then planning). */
  checking: boolean;
  /** Any request of the person's about the sync is running (a check, a plan for the sheet or for Apply all, an apply): while it is, another one does nothing. */
  busy: boolean;
  /** What the apply under way runs: how many operations and the names of their plugins, for the note ("Applying 3 changes…"). */
  progress: ApplyProgress | null;
  check(): Promise<void>;
  /** Asks for a whole plan; one already being made makes one more after it. A notice reports failures. Never rejects. */
  replan(): Promise<void>;
  openReview(options?: ReviewOptions): Promise<void>;
  selectTarget(pluginId: string, targetId: string): Promise<void>;
  syncPlugin(pluginId: string, targetId: string, shown: CellStatus): Promise<void>;
  resolvingSources: readonly string[];
  resolveOne(pluginId: string): Promise<void>;
  /** Dismisses the review before an apply starts. */
  closeReview(): void;
  /** Closes the review and applies its plan in the background. A fresh scoped review reports a refusal in place. Never rejects. */
  apply(options?: ApplyOptions): Promise<void>;
  applyAll(): Promise<void>;
  adopt(snapshot: Snapshot, options?: { replan?: boolean }): void;
}

const SyncContext = React.createContext<SyncApi | null>(null);

export function SyncProvider({ children }: { children?: React.ReactNode }) {
  const registry = useRegistry();
  const { snapshot } = registry;
  const notify = useNotify();
  // What the callbacks read, so they stay the same from one render to the next.
  const send = React.useRef(registry.request);
  send.current = registry.request;
  const take = React.useRef(registry.adopt);
  take.current = registry.adopt;
  const say = React.useRef(notify);
  say.current = notify;
  const snapshotRef = React.useRef<Snapshot | null>(snapshot);
  snapshotRef.current = snapshot;

  const [heldPlan, setHeldPlan] = React.useState<HeldPlan | null>(null);
  const [review, setReview] = React.useState<Review | null>(null);
  const [checking, setChecking] = React.useState(false);
  const [resolvingSources, setResolvingSources] = React.useState<string[]>([]);
  const [busy, setBusy] = React.useState(false);
  const [progress, setProgress] = React.useState<ApplyProgress | null>(null);
  // The same state as the guards read it, without waiting for a render.
  const planRef = React.useRef<HeldPlan | null>(null);
  const reviewRef = React.useRef<Review | null>(null);
  const working = React.useRef(false);
  // The revision the window last knew, whoever brought it: a mutation's snapshot here, the refresh's through the registry (the effect below).
  const seen = React.useRef<number | null>(null);
  // The plan being made: one at a time. `again`: asked for while it ran, so one more follows. `loud`: somebody who wants to hear of a failure asked.
  const planning = React.useRef<Promise<void> | null>(null);
  const again = React.useRef(false);
  const loud = React.useRef(false);

  React.useEffect(() => {
    if (snapshot) seen.current = snapshot.registry.revision;
  }, [snapshot]);

  const hold = React.useCallback((next: Plan | null, observation = planObservation(snapshotRef.current)) => {
    const held = next ? { plan: next, observation } : null;
    planRef.current = held;
    setHeldPlan(held);
  }, []);
  const report = React.useCallback((e: unknown) => {
    say.current(`That did not complete: ${message(e)}`, { kind: 'error' });
  }, []);

  // A hidden WebView may be suspended. Reserve the review in the native
  // process before displaying it, and hold it through a confirmed apply.
  const gate = React.useRef(Promise.resolve());
  const reserve = React.useCallback((open: boolean) => {
    const next = gate.current.then(async () => {
      if (inTauri) await invoke('plugin_review', { open });
    });
    gate.current = next.catch(report);
    return next;
  }, [report]);
  React.useEffect(() => {
    // A replacement WebView cannot resume the previous sheet.
    void reserve(false);
  }, [reserve]);
  const show = React.useCallback(async (next: Review): Promise<void> => {
    try { await reserve(true); } catch { return; }
    reviewRef.current = next;
    setReview(next);
  }, [reserve]);
  const hide = React.useCallback(() => {
    reviewRef.current = null;
    setReview(null);
  }, []);

  /** One request of the person's at a time. Resolves with what `flow` returned, or undefined when another request was running or `flow` failed (and was reported). */
  const attempt = React.useCallback(
    async <T,>(flow: () => Promise<T>): Promise<T | undefined> => {
      if (working.current) return undefined;
      working.current = true;
      setBusy(true);
      try {
        return await flow();
      } catch (e) {
        report(e);
        return undefined;
      } finally {
        working.current = false;
        setBusy(false);
      }
    },
    [report],
  );

  const refreshPlan = React.useCallback(async (): Promise<Plan> => {
    const observation = planObservation(snapshotRef.current);
    const fresh = await send.current<Plan>('plan');
    hold(fresh, observation);
    return fresh;
  }, [hold]);

  const make = React.useCallback(
    (quiet: boolean): Promise<void> => {
      if (planning.current) {
        again.current = true;
        if (!quiet) loud.current = true;
        return planning.current;
      }
      loud.current = !quiet;
      // The guard is in place before anything runs, so even a request that fails at once finds it set and clears it.
      let release!: () => void;
      const guard = new Promise<void>(done => {
        release = done;
      });
      planning.current = guard;
      void (async () => {
        try {
          do {
            again.current = false;
            await refreshPlan();
          } while (again.current);
        } catch (e) {
          if (loud.current) report(e);
        } finally {
          planning.current = null;
          release();
        }
      })();
      return guard;
    },
    [refreshPlan, report],
  );

  const replan = React.useCallback((): Promise<void> => make(false), [make]);

  const adopt = React.useCallback(
    (next: Snapshot, options?: { replan?: boolean }): void => {
      const before = seen.current;
      seen.current = next.registry.revision;
      snapshotRef.current = next;
      take.current(next);
      if (options?.replan === false || before === null || before === next.registry.revision || displayedPlan(next, planRef.current)) return;
      void make(false);
    },
    [make],
  );

  const resolveOne = React.useCallback(
    async (pluginId: string): Promise<void> => {
      await attempt(async () => {
        const plugin = snapshotRef.current?.registry.plugins.find(p => p.id === pluginId);
        const before = plugin?.upstream_revision;
        const beforeBuilds = JSON.stringify(plugin?.distributions ?? []);
        setResolvingSources(ids => (ids.includes(pluginId) ? ids : [...ids, pluginId]));
        try {
          const showSnapshot = (next: Snapshot) => adopt(next, { replan: false });
          const resolved = await resolvePlugin(send.current, pluginId, showSnapshot);
          showSnapshot(resolved);
          const after = resolved.registry.plugins.find(p => p.id === pluginId);
          const name = after?.name ?? plugin?.name ?? pluginId;
          const changed =
            (!!after?.upstream_revision && after.upstream_revision !== before) ||
            JSON.stringify(after?.distributions ?? []) !== beforeBuilds;
          say.current(changed ? `${name}: updated source detected.` : `${name}: up to date.`);
          void make(false);
        } finally {
          setResolvingSources(ids => ids.filter(id => id !== pluginId));
        }
      });
    },
    [attempt, adopt, make],
  );

  const check = React.useCallback(async (): Promise<void> => {
    await attempt(async () => {
      setChecking(true);
      try {
        // The plan first: the snapshot is then of the revision the plan is for, and `adopt` plans nothing more.
        const result = await send.current<CheckResult>('check');
        hold(result.plan, planObservation(result.snapshot));
        adopt(result.snapshot, { replan: false });
      } finally {
        setChecking(false);
      }
    });
  }, [attempt, hold, adopt]);

  const openReview = React.useCallback(
    async (options: ReviewOptions = {}): Promise<void> => {
      if (options.plan) {
        if (progress) return;
        await show({ plan: options.plan, target_id: null, plugin_id: options.pluginId, reinstall: options.pluginId });
        return;
      }
      const target = options.targetId ? snapshotRef.current?.registry.targets.find(t => t.id === options.targetId) : undefined;
      if (options.targetId && !target) return;
      const fresh = await attempt(() => (target ? send.current<Plan>('plan', { target_id: target.id }) : refreshPlan()));
      if (!fresh) return;
      await show({ plan: fresh, target_id: target?.id ?? null });
    },
    [attempt, progress, refreshPlan, show],
  );

  const selectTarget = React.useCallback(
    async (pluginId: string, targetId: string): Promise<void> => {
      const snapshot = snapshotRef.current;
      if (!snapshot) return;
      await attempt(async () => {
        const next = await registryWrite(send.current, snapshot.registry.revision, 'select_plugin_target', {
          id: pluginId,
          target_id: targetId,
        });
        adopt(next);
      });
    },
    [attempt, adopt],
  );

  const pluginPlan = React.useCallback(async (pluginId: string, targetId: string): Promise<Plan> => {
    const plan = await send.current<Plan>('plan', { plugin_id: pluginId, target_id: targetId });
    if (
      plan.operations.some(
        o => o.plugin_id !== pluginId || o.target_id !== targetId || !['install', 'activate', 'update', 'reinstall'].includes(o.kind),
      )
    ) {
      throw new Error('This plan includes other changes. Open Review to see the full plan.');
    }
    return plan;
  }, []);

  const closeReview = React.useCallback((): void => {
    hide();
    void reserve(false);
  }, [hide, reserve]);

  const refreshAfterRefusal = React.useCallback(
    async (refusal: string, scope?: ApplyScope): Promise<boolean> => {
      hold(null);
      try {
        adopt(await send.current<Snapshot>('snapshot'), { replan: false });
      } catch {
        /* the next focus or tick of the window reads it again */
      }
      if (!scope || (!scope.target_id && !scope.reinstall)) {
        void make(true);
        return false;
      }
      const plan =
        scope.target_id && scope.plugin_id
          ? await pluginPlan(scope.plugin_id, scope.target_id)
          : await send.current<Plan>(
              'plan',
              scope.reinstall ? { reinstall: scope.reinstall, plugin_id: scope.reinstall } : { target_id: scope.target_id },
            );
      await show({ ...scope, plan, refusal });
      return true;
    },
    [adopt, hold, make, pluginPlan, show],
  );

  const applyPlan = React.useCallback(
    async (planned: Plan, choice: Choice, scope?: ApplyScope, piChoices?: PiChoices): Promise<void> => {
      const sent = applyRequest(planned, choice, piChoices);
      if (!sent) return;
      await attempt(async () => {
        await reserve(true);
        hide();
        setProgress(sent.progress);
        try {
          let answer: Snapshot;
          try {
            answer = await send.current<Snapshot>('apply', sent.payload);
          } catch (e) {
            setProgress(null);
            try {
              if (await refreshAfterRefusal(message(e), scope)) return;
            } catch (refreshError) {
              throw new Error(`${message(e)}. Could not refresh the review: ${message(refreshError)}`);
            }
            throw e;
          }
          // A single plugin has already been checked on its target. Its reply
          // deliberately has no whole-list plan. Scanning every other profile
          // here would keep the next addition waiting behind unrelated CLIs.
          adopt(answer, { replan: false });
          hold(null);
          if (!scope?.plugin_id && !answer.sync.plan) await make(false);
          say.current(appliedMessage(planned, answer), answer.status === 'failed' ? { kind: 'error' } : undefined);
        } finally {
          setProgress(null);
          if (!reviewRef.current) await reserve(false);
        }
      });
    },
    [attempt, adopt, hold, hide, reserve, make, refreshAfterRefusal],
  );

  const apply = React.useCallback(
    async (options: ApplyOptions = {}): Promise<void> => {
      const open = reviewRef.current;
      if (!open) return;
      await applyPlan(open.plan, options.choice ?? 'confirm', open, options.piChoices);
    },
    [applyPlan],
  );

  const syncPlugin = React.useCallback(
    async (pluginId: string, targetId: string, shown: CellStatus): Promise<void> => {
      const shownPlan = displayedPlan(snapshotRef.current, planRef.current);
      const fresh = await attempt(async () => {
        const plan = await pluginPlan(pluginId, targetId);
        if (shown.kind === 'unscanned') adopt(await send.current<Snapshot>('snapshot'), { replan: false });
        return plan;
      });
      if (!fresh) return;
      const scope = { plugin_id: pluginId, target_id: targetId };
      if (mustReview(shownPlan, fresh, shown)) await show({ plan: fresh, ...scope });
      else await applyPlan(fresh, 'confirm', scope);
    },
    [attempt, pluginPlan, adopt, applyPlan, show],
  );

  const applyAll = React.useCallback(async (): Promise<void> => {
    if (working.current) return;
    // What the note showed: the plan of the snapshot's revision, if any.
    const shown = displayedPlan(snapshotRef.current, planRef.current);
    const fresh = await attempt(refreshPlan);
    if (!fresh) return;
    if (mustReview(shown, fresh)) await show({ plan: fresh, target_id: null });
    else await applyPlan(fresh, 'confirm');
  }, [attempt, refreshPlan, show, applyPlan]);

  const [nativeTimer, setNativeTimer] = React.useState(false);
  const watch = !!snapshot?.registry.settings.auto_sync && !!snapshot.registry.settings.watch_local;
  const background = !!snapshot?.registry.settings.auto_sync && !!snapshot.registry.settings.background_sync;
  React.useEffect(() => {
    if (!inTauri || !snapshot) return;
    let live = true;
    void invoke('plugin_background', { enabled: background, watch }).then(() => {
      if (live) setNativeTimer(background);
    }).catch(e => {
      if (live) say.current(message(e), { kind: 'error' });
    });
    return () => { live = false; };
  }, [background, watch, !!snapshot]);
  React.useEffect(() => {
    if (!inTauri) return;
    const unlisten = [
      listen('plugin-inventory', () => void registry.reload()),
      listen<string>('plugin-sync-error', event => say.current(event.payload, { kind: 'error' })),
      listen('harness-busy', () => say.current('Wait for the current operation to finish before quitting.', { kind: 'error' })),
    ];
    return () => { for (const listener of unlisten) void listener.then(stop => stop()); };
  }, [registry.reload]);

  const lastAutomatic = React.useRef(0);
  // Keep the hourly schedule even with an empty list. Adding the first
  // installed plugin must not start a full sync in front of the second.
  const automatic = snapshot?.registry.settings.auto_sync;
  React.useEffect(() => {
    if (!automatic) { lastAutomatic.current = 0; return; }
    let timer: number;
    const run = () => {
      if (working.current || planning.current || reviewRef.current) {
        timer = window.setTimeout(run, 60_000);
        return;
      }
      lastAutomatic.current = Date.now();
      if (!nativeTimer) timer = window.setTimeout(run, 60 * 60 * 1000);
      if (!snapshotRef.current?.registry.plugins.length) return;
      void attempt(async () => {
        setChecking(true);
        try {
          const next = await send.current<Snapshot>('sync_now', { automatic: true });
          hold(null);
          adopt(next, { replan: false });
          if (next.failures?.length) say.current(next.failure_summary || next.failures.join(' '), { kind: 'error' });
          else if (next.applied) say.current(`Plugin sync applied ${plural(next.applied, 'change')}.`);
        } finally {
          setChecking(false);
        }
      });
    };
    const listener = nativeTimer ? listen('plugin-sync-due', run) : null;
    if (!nativeTimer || !lastAutomatic.current) {
      timer = window.setTimeout(run, Math.max(0, lastAutomatic.current + 3_600_000 - Date.now()));
    }
    return () => {
      window.clearTimeout(timer);
      if (listener) void listener.then(stop => stop());
    };
  }, [automatic, nativeTimer, attempt, hold, adopt]);

  const plan = displayedPlan(snapshot, heldPlan);
  const api = React.useMemo<SyncApi>(
    () => ({
      plan,
      planFor: plan?.revision ?? null,
      review,
      checking,
      busy,
      progress,
      check,
      replan,
      openReview,
      selectTarget,
      syncPlugin,
      resolvingSources,
      resolveOne,
      closeReview,
      apply,
      applyAll,
      adopt,
    }),
    [
      plan,
      review,
      checking,
      busy,
      progress,
      check,
      replan,
      openReview,
      selectTarget,
      syncPlugin,
      resolvingSources,
      resolveOne,
      closeReview,
      apply,
      applyAll,
      adopt,
    ],
  );
  return <SyncContext.Provider value={api}>{children}</SyncContext.Provider>;
}

export function useSync(): SyncApi {
  const api = React.useContext(SyncContext);
  if (!api) throw new Error('useSync needs a SyncProvider above it');
  return api;
}
