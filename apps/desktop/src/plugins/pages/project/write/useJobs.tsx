import * as React from 'react';
import type { Job } from '../../../types.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from '../../../registry.tsx';
import { brief, message } from '../../../format.ts';
import { editBlockedReason, endedBetween, isRunning, outcomeOf, runningJob, runningOn, upsertJob } from './jobs.ts';

/** How often the runs are read while one is going: the runtime keeps them in files and sends no event. */
export const POLL_MS = 2000;
/** The requests that start a run of a project: the AI runs (`create_project`, `project_job`) and a rebuild (`rebuild_project`, which runs no AI); an edit by hand and a deletion are not runs. */
export type WriteAction = 'create_project' | 'project_job' | 'rebuild_project' | 'adapt';

/** The AI runs of the runtime, for every page of the window. The jobs are the runtime's: read on mount, after a start and a cancel, and every `POLL_MS` while one is running, so a reload of the
 * window, the tab and the project left and opened again all find a run going (ADR-0032 decision 7). A run that was seen running and is over says its outcome in the runtime's words, once. */
export interface JobsApi {
  /** What the runtime holds, newest first (project runs and adaptations): empty until the first reading. */
  jobs: Job[];
  /** The AI run in progress, if any. */
  running: Job | null;
  active: readonly Job[];
  startingRebuilds: number;
  /** Why this project's archive cannot be changed right now. */
  blocked(id: string): string | null;
  /** Counts the project runs that ended while this window watched, and the times a page asked for the projects to be read again (`refresh`). A page that shows what a run or an edit writes (the list of
   * projects, the open project) reads it again when this changes. */
  settled: number;
  /** The ids of the runs asked to stop that are still going: the runtime ends them a moment later. */
  cancelling: readonly string[];
  /** Why the last reading of the jobs failed, or null: the next one tries again. */
  error: string | null;
  /** Sends `create_project` or `project_job` with the payload of `jobs.ts`. Resolves when the runtime started the run (the card shows at once); rejects with the runtime's own refusal, before any run was paid for. */
  start(action: WriteAction, payload: Record<string, unknown>): Promise<void>;
  /** Asks the runtime to stop a run. Rejects with the runtime's words. */
  cancel(id: string): Promise<void>;
  /** Asks for the list of projects and the open project to be read again: what a change by hand (an edit that is no AI run) wrote is not told by any run that ends. It moves `settled`. */
  refresh(): void;
}

const JobsContext = React.createContext<JobsApi | null>(null);

export function ProjectJobsProvider({ children }: { children?: React.ReactNode }) {
  const { request, snapshot, reload } = useRegistry();
  const notify = useNotify();
  const send = React.useRef(request);
  send.current = request;
  const say = React.useRef(notify);
  say.current = notify;
  const [jobs, setJobs] = React.useState<Job[]>([]);
  const [settled, setSettled] = React.useState(0);
  const [asked, setAsked] = React.useState<string[]>([]);
  const [error, setError] = React.useState<string | null>(null);
  const [starting, setStarting] = React.useState<readonly string[]>([]);
  const rebuilds = React.useRef(new Set<string>());
  /** The list the next reading is compared with, without waiting for a render. */
  const held = React.useRef<Job[]>([]);
  const live = React.useRef(true);
  const reading = React.useRef<Promise<void> | null>(null);
  const updates = React.useRef(0);
  const reported = React.useRef(new Set<string>());

  const settle = React.useCallback((ended: Job[]) => {
    const unseen = ended.filter(job => !reported.current.has(job.id));
    if (!unseen.length) return;
    void reload();
    setSettled(n => n + 1);
    for (const job of unseen) {
      reported.current.add(job.id);
      const outcome = outcomeOf(job);
      if (outcome) say.current(brief(outcome.text), outcome.error ? { kind: 'error' } : undefined);
    }
  }, [reload]);

  /** A list of jobs the runtime sent: kept when it differs, and what ended since the last one is said. */
  const take = React.useCallback((next: Job[]) => {
    if (!live.current) return;
    const ended = endedBetween(held.current, next);
    if (JSON.stringify(next) !== JSON.stringify(held.current)) setJobs(next);
    held.current = next;
    setAsked(now => {
      const going = now.filter(id => next.some(job => job.id === id && isRunning(job)));
      return going.length === now.length ? now : going;
    });
    settle(ended);
  }, [settle]);

  const read = React.useCallback((): Promise<void> => {
    if (reading.current) return reading.current;
    const observed = updates.current;
    const pending = async () => {
      try {
        const next = await send.current<Job[]>('jobs');
        if (!live.current || observed !== updates.current) return;
        setError(null);
        take(Array.isArray(next) ? next : []);
      } catch (e) { if (live.current && observed === updates.current) setError(message(e)); }
    };
    reading.current = pending().finally(() => { reading.current = null; });
    return reading.current;
  }, [take]);

  // Once on mount: a run that is going when the window opens (or opens again) is found.
  React.useEffect(() => {
    live.current = true;
    void read();
    return () => { live.current = false; };
  }, [read]);

  // Keep the latest phases available to every screen throughout a run.
  const active = React.useMemo(() => jobs.filter(isRunning), [jobs]);
  const going = active.length > 0;
  React.useEffect(() => {
    if (!going) return undefined;
    const timer = setInterval(() => { void read(); }, POLL_MS);
    return () => clearInterval(timer);
  }, [going, read]);

  // A registry snapshot can discover a job while a jobs request still holds an older list.
  // Keep the new jobs immediately so polling follows them even if that older answer arrives later.
  const fromRegistry = snapshot?.jobs;
  React.useEffect(() => {
    const known = new Set(held.current.map(job => job.id));
    const discovered = fromRegistry?.filter(job => isRunning(job) && !known.has(job.id));
    if (!discovered?.length) return;
    updates.current++;
    take([...discovered, ...held.current]);
  }, [fromRegistry, take]);

  const start = React.useCallback(async (action: WriteAction, payload: Record<string, unknown>): Promise<void> => {
    const rebuild = action === 'rebuild_project' && typeof payload.id === 'string' ? payload.id : null;
    if (rebuild !== null) {
      if (rebuilds.current.has(rebuild)) return;
      rebuilds.current.add(rebuild);
      setStarting([...rebuilds.current]);
    }
    try {
      const job = await send.current<Job>(action, payload);
      // An older poll must not erase the acknowledgement or move a completed job back to running.
      if (live.current && job && typeof job.id === 'string') {
        const known = held.current.find(entry => entry.id === job.id);
        if (known) {
          if (!isRunning(known)) settle([known]);
          return;
        }
        updates.current++;
        take(upsertJob(held.current, job));
      }
    }
    catch (e) {
      // A refusal may be that another run goes (one started by `mukade plugins` or by another client, which this window has not read yet): the runs are read again, so the card shows and the buttons say why.
      void read();
      throw e;
    } finally {
      if (rebuild !== null) {
        rebuilds.current.delete(rebuild);
        if (live.current) setStarting([...rebuilds.current]);
      }
    }
  }, [take, read, settle]);

  const cancel = React.useCallback(async (id: string): Promise<void> => {
    await send.current('cancel_job', { id });
    if (live.current) setAsked(now => (now.includes(id) ? now : [...now, id]));
    await read();
  }, [read]);

  const refresh = React.useCallback((): void => setSettled(n => n + 1), []);

  const running = React.useMemo(() => runningJob(jobs), [jobs]);
  const blocked = React.useCallback((id: string) => starting.includes(id) ? 'Starting rebuild…' : editBlockedReason(runningOn(jobs, id)), [jobs, starting]);
  const api = React.useMemo<JobsApi>(() => ({
    jobs, running, active, startingRebuilds: starting.filter(id => !runningOn(active, id)).length, blocked, settled, cancelling: asked, error, start, cancel, refresh,
  }), [jobs, running, active, starting, blocked, settled, asked, error, start, cancel, refresh]);
  return <JobsContext.Provider value={api}>{children}</JobsContext.Provider>;
}

/** The AI runs of the window. The provider is mounted once, above every page (App.tsx). */
export function useJobs(): JobsApi {
  const api = React.useContext(JobsContext);
  if (!api) throw new Error('useJobs needs a ProjectJobsProvider above it');
  return api;
}
