// The window's state: one object, changed by the controller (controller.ts), read by the screens when they draw. Plain data and
// the functions that read it, so node tests them without a window.

import type { Questions } from './questions.ts';
import type { Found, Installation, SessionRow, Transcript } from './types.ts';
import { visible, type Place } from './tree.ts';

/** The four places of the title bar, and Help, which is a tool of the bar and not a place. */
export type ViewId = 'sessions' | 'chat' | 'harnesses' | 'plugins' | 'help';

/** What the pane of the selected session shows. */
export type SessionTab = 'overview' | 'conversation' | 'raw' | 'ask';

/** The sections of Harnesses: three filters of the installed copies, and one card for each harness. */
export type HarnessSection = 'all' | 'attention' | 'portable' | 'overview';

/** The sections of Plugins. */
export type PluginSection = 'library' | 'workflows' | 'projects' | 'activity';

export interface ReaderState {
  key: string;
  id: string;
  transcript: Transcript | null;
  /** 0: every turn. */
  turns: number;
  /** A read is running: the first one, or another turn range with the turns read before still shown. */
  reading: boolean;
  jumpTo?: string;
  questions: Questions;
  /** The entry the Raw tab shows. */
  rawEntry: string | null;
  /** The native records of that entry, once read. */
  raw: unknown[] | null;
  error: string | null;
}

export type ReadState = { kind: 'loading' | 'ready' } | { kind: 'error'; message: string };

export interface State {
  view: ViewId;
  /** The person's choice for every session they go through: read it with `shownTab`, which knows the sessions that cannot be read. */
  sessionTab: SessionTab;
  /** Where the list and the session take turns (a narrow window), the session has the place. */
  sessionOpen: boolean;
  harnessSection: HarnessSection;
  pluginSection: PluginSection;
  installations: Installation[];
  installation: string | null;
  inventoryRead: ReadState;
  sessionsRead: ReadState;
  rows: SessionRow[];
  /** The folder filter: null All, '' Unknown, else the cwd. */
  folder: string | null;
  query: string;
  searchHits?: ReadonlySet<string>;
  /** The parents folded away (a parent is open unless it is here). */
  collapsed: Set<string>;
  selected: string | null;
  reader: ReaderState | null;
  defaultTurns: number;
  scan: string[];
  /** The job the status row names; null when idle. */
  job: string | null;
  status: string;
  statusError: boolean;
  counts: string;
  lastExport: string | null;
  /** Why the command line the window asks (`mukade serve`) cannot be used; null while it answers. */
  commandLine: string | null;
}

export function createState(): State {
  return {
    view: 'sessions',
    sessionTab: 'overview',
    sessionOpen: false,
    harnessSection: 'all',
    pluginSection: 'library',
    installations: [],
    installation: null,
    inventoryRead: { kind: 'loading' },
    sessionsRead: { kind: 'ready' },
    rows: [],
    folder: null,
    query: '',
    collapsed: new Set(),
    selected: null,
    reader: null,
    defaultTurns: 50,
    scan: [],
    job: null,
    status: 'Starting…',
    statusError: false,
    counts: '',
    lastExport: null,
    commandLine: null,
  };
}

export function currentInstallation(state: State): Installation | undefined {
  return state.installations.find((item) => item.key === state.installation);
}

export function selectedRow(state: State): SessionRow | undefined {
  return state.rows.find((row) => row.id === state.selected);
}

/** The tab the pane shows: a session that cannot be read has its overview only. */
export function shownTab(state: State): SessionTab {
  return selectedRow(state)?.unreadable ? 'overview' : state.sessionTab;
}

/** What the session list shows: the folder's rows as a tree, filtered by the search, less the folded parents' children. */
export function visiblePlaces(state: State): Place[] {
  return visible(state.rows, state.folder, state.query, state.collapsed, state.searchHits);
}

/** Normalized comparison key for a filesystem path (case-, slash-, and verbatim-prefix-insensitive on Windows). */
export function pathKey(path: string): string {
  const stripped = path
    .replace(/^(?:\\\\\?\\UNC\\|\/\/\?\/UNC\/)/i, '\\\\')
    .replace(/^(?:\\\\\?\\|\/\/\?\/)/, '');
  const windows = /^[A-Za-z]:|^\\\\/.test(stripped);
  if (windows) return stripped.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  return stripped === '/' ? '/' : stripped.replace(/\/+$/, '');
}

export interface FolderStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/**
 * Reads kept scan folders and migrates legacy `sandboxes.json` roots once, returning any warning to show: the window's own
 * (`migrationWarning`, a file it could not read) is said once too, as the migration it ends, else a persistence warning.
 */
export function migrateLegacyScanFolders(
  storage: FolderStorage | null,
  scanKey: string,
  migratedKey: string,
  migratedScan: readonly string[] | undefined,
  migrationWarning?: string,
): { kept: string[]; warning: string | null } {
  let kept: string[] = [];
  if (storage) {
    try {
      const parsed: unknown = JSON.parse(storage.getItem(scanKey) ?? '[]');
      if (Array.isArray(parsed)) kept = parsed.map(String);
    } catch {
      kept = [];
    }
  }
  if (!migratedScan?.length && !migrationWarning) return { kept, warning: null };
  let shouldMigrate = true;
  if (storage) {
    try { shouldMigrate = storage.getItem(migratedKey) !== '1'; } catch { shouldMigrate = true; }
  }
  if (!shouldMigrate) return { kept, warning: null };
  const merged = [...kept];
  const seen = new Set(merged.map(pathKey));
  for (const dir of migratedScan ?? []) {
    const key = pathKey(dir);
    if (!seen.has(key)) {
      seen.add(key);
      merged.push(dir);
    }
  }
  let warning = migrationWarning ?? null;
  if (storage) {
    try {
      storage.setItem(scanKey, JSON.stringify(merged));
      storage.setItem(migratedKey, '1');
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      warning ??= `Legacy sandbox folders were loaded for this session but could not be saved: ${detail}`;
    }
  }
  return { kept: merged, warning };
}

/** The portable folders (a Vago marker, or a legacy Mukade sandbox) among what a scan found, once each. */
export function portableFolders(found: readonly Found[]): string[] {
  const folders = new Map<string, string>();
  for (const one of found) if (one.folder && !folders.has(pathKey(one.folder))) folders.set(pathKey(one.folder), one.folder);
  return [...folders.values()];
}

/** Deduplicates scan results outside standard stores, keeping a portable copy's folder root over its inner store. */
export function collectScannedTargets(
  found: readonly Found[],
  standardStores: readonly (string | undefined)[],
  existingScan: readonly string[],
): { targets: string[]; fresh: string[] } {
  const standardKeys = new Set(standardStores.filter((store): store is string => Boolean(store)).map(pathKey));
  const existingKeys = new Set(existingScan.map(pathKey));
  const seen = new Set<string>();
  const targets: string[] = [];
  for (const one of found) {
    if (standardKeys.has(pathKey(one.store))) continue;
    const target = one.folder ?? one.store;
    const key = pathKey(target);
    if (seen.has(key)) continue;
    seen.add(key);
    targets.push(target);
  }
  const fresh = targets.filter((dir) => !existingKeys.has(pathKey(dir)));
  return { targets, fresh };
}
