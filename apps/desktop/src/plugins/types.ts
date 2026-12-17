export interface Distribution {
  harness: string;
  path: string;
  version: string;
  origin?: 'native' | 'manual';
  source_revision?: string;
  source_digest?: string;
  name?: string;
}
export interface Plugin {
  id: string;
  name: string;
  source: string;
  policy: 'pinned' | 'stable' | 'head';
  pinned_version: string;
  targets: string[];
  distributions: Distribution[];
  resolved_source?: string;
  store_plugin?: string;
  selection?: 'direct' | 'store';
  pin_lock?: { source: string; version: string; selection: string | null; commit?: string; external: Record<string, string> };
  source_error?: string;
  upstream_revision?: string;
  upstream_version?: string;
  last_checked?: string;
}
export interface Target {
  id: string;
  harness: string;
  name: string;
  root: string;
  executable: string;
  enabled: boolean;
}
export interface Registry {
  schema: number;
  revision: number;
  plugins: Plugin[];
  targets: Target[];
  settings: { auto_sync: boolean; background_sync?: boolean };
}
export interface InstalledPlugin {
  id: string;
  registry_id?: string;
  component?: string;
  name: string;
  version: string;
  path: string;
  managed: boolean;
  present?: boolean;
  plugin_name?: string | null;
  enabled?: boolean;
  removal_protected?: boolean;
}
export interface Inventory {
  target_id: string;
  complete: boolean;
  unscanned?: boolean;
  error: string | null;
  warnings?: string[];
  plugins: InstalledPlugin[];
  supported: boolean;
}
export interface Activity {
  id: string;
  time: string;
  action: string;
  status: string;
  message: string;
}
export interface SyncTimes {
  checked: string | null;
  synced: string | null;
}
export type PlanOverlap = { target_id: string; plugin_ids: string[] } & (
  | { kind: 'shared_replacement' | 'installed_original'; replaced: string; installed_id?: string }
  | { kind: 'duplicate_plugin'; plugin_name: string; native_ids: string[] }
);
export interface SurfaceWarning {
  target_id: string;
  installed_skills?: number;
  exposed_skills: number;
  threshold: number;
  by_plugin: { plugin_id: string; name: string; installed_skills?: number; skills: number }[];
  unmanaged_skills?: number;
}
/** `installed_since`: the counts were dropped because a plugin was installed on its own since the last full check (the list did not change). */
export interface SyncStatus {
  last_check: string | null;
  last_sync: string | null;
  revision: number | null;
  pending: number | null;
  blockers: number | null;
  errors: number | null;
  plan?: Plan | null;
  observation?: string;
  warnings?: string[];
  overlaps?: PlanOverlap[];
  surface_warnings?: SurfaceWarning[];
  installed_since?: boolean;
  targets: Record<string, SyncTimes>;
}
/** Apply adds a verified count, its outcome, deferred changes and blockers, and the number of removals skipped by request. */
export interface Snapshot {
  registry: Registry;
  inventory: Inventory[];
  activity: Activity[];
  sync: SyncStatus;
  applied?: number;
  status?: 'complete' | 'partial' | 'failed';
  failures?: string[];
  failure_summary?: string;
  left_out?: string[];
  skipped_removals?: number;
  skipped_replacements?: number;
}
export interface Discovered {
  harness: string;
  name: string;
  executable: string;
  version: string | null;
  config_root: string | null;
}
/** `present` is on a removal, and only when the entry it removes has no files (false); a removal without it uninstalls a real copy. */
/** `native_id` is on a removal: the harness's own id of what it uninstalls. */
export interface Operation {
  target_id: string;
  plugin_id: string;
  name: string;
  kind: string;
  from_version: string;
  to_version: string;
  reason: string;
  present?: boolean;
  native_id?: string;
  previous_id?: string | null;
  replaces_existing?: boolean;
  artifact?: { digest: string; native_id?: string };
}
/** `native_id` is the installed copy that holds the plugin back: the one a person can adopt. */
export interface Blocked {
  target_id: string;
  plugin_id: string;
  reason: string;
  native_id?: string;
}
export interface Plan {
  id: string;
  revision: number;
  operations: Operation[];
  profiles?: Record<string, Pick<Target, 'name' | 'root' | 'harness'>>;
  blockers: string[];
  blocked?: Blocked[];
  warnings?: string[];
  overlaps?: PlanOverlap[];
  surface_warnings?: SurfaceWarning[];
}
export interface CheckResult {
  snapshot: Snapshot;
  plan: Plan;
  errors: { plugin_id: string; message: string }[];
}
/** The review sheet that is open: a plan, and the harness it was made for (null for the whole plan). A one-harness plan is never the plan the note and the table read. */
export interface Review {
  plan: Plan;
  target_id: string | null;
  plugin_id?: string;
  reinstall?: string;
  refusal?: string;
}
/** An apply under way: the plan, how many operations it runs (the removals it leaves out are not counted) and the names of their plugins, for the note and the sheet. */
export interface ApplyProgress {
  total: number;
  names: string;
}
export type Transport = <T>(action: string, payload?: Record<string, unknown>) => Promise<T>;
