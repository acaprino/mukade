export interface Distribution {
  harness: string;
  path: string;
  version: string;
  origin?: 'native' | 'manual' | 'mukade' | 'muro';
  custom_instructions_digest?: string;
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
  project?: string;
  native_project?: string;
  resolved_project?: ResolvedProject;
  project_source_error?: string;
  custom_instructions_dir?: string;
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
  projects?: ProjectFile[];
  settings: { ai?: AiSettings; auto_sync: boolean; auto_install_update?: boolean; auto_restore?: boolean; removal_policy?: 'keep' | 'remove' | 'immediate'; background_sync?: boolean; watch_local?: boolean };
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
export type ActivityFilter = 'all' | 'sync' | 'ai' | 'problems';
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
  jobs?: Job[];
  data_dir?: string;
  custom_instructions?: InstructionState[];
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
export type PiResource = 'extensions' | 'skills' | 'prompts' | 'themes';
export type PiFilters = Partial<Record<PiResource, string[]>> & { autoload?: boolean };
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
  pi_review?: { filters: PiFilters | null };
  pi_source?: { source: string; pin: string; digest: string };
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

export interface ResolvedProject { path:string; digest:string; harnesses:string[] }
export interface InstructionState { plugin_id:string; path:string; files:string[]; digest:string; error?:string; stale_harnesses:string[] }
export type AiEngine = 'harness'|'api';
export type AiHarness = 'claude-code'|'codex'|'hermes'|'opencode';
/** `harness_model` is the model the coding agent starts with, empty when none was chosen and the agent picks its own; `model` is the API's. */
export interface AiSettings { engine:AiEngine; harness:AiHarness; harness_model:string; budget_usd:number; api_base:string; model:string; api_key_env:string }
/** A model a coding agent lists (`models {harness}`): `value` is what the agent takes as its model. */
export interface AgentModel { value:string; name:string; description:string }
export interface ProjectFile { id:string; path:string }
/** What a running AI run did last, from its log (`jobs::activity`): the last tool it used or line it said, and when the log last grew (Unix seconds). */
export interface JobActivity { action:string|null; updated:number|null }
export interface Job { id:string; kind?:'project'; plugin_id?:string; harness?:string; agent?:string; project_id?:string; operation?:string; title?:string; file?:string; status:string; phase:string; budget_usd:number|null; model?:string; log_path:string; message:string; time:string|number; activity?:JobActivity|null; cost_usd?:number }
export interface McpStatus { target_id:string; supported:boolean; registered:boolean; current:boolean }
export interface ProjectMeta { schema:number; name:string; slug:string; version:string; author:string; created:string; changed:string; repository:{url:string;branch:string;tag_prefix:string}|null; builtin:boolean }
export interface FactoryVersions {
  built_with_mukade?: string | null;
  mukade_version?: string | null;
  /** Older project files and factory responses. */
  built_with_muro?: string | null;
  muro_version?: string | null;
}

/** What the action `projects` returns for each listed project: its id and file, then what `mukade factory project info` knows in short (a count the runtime does not send is absent), or `error` when the file is missing or invalid. */
export type NativeTicket = { id: string; revision: { file: string; digest: string; [name: string]: string } };
export type NativeEnrollment = { error: string } | { plugins: number; skills: number; workflows: number; applied: number; warnings: string[] };
export interface ProjectSummary extends ProjectFile, FactoryVersions { project?:ProjectMeta; plugin?:{name:string;slug:string;version:string}; inputs?:number; capabilities?:number; entries?:number; examples?:number; records?:number; runs?:number; digest?:string; export_harnesses?:string[]; error?:string; missing?:boolean; relocated?:boolean; native?:NativeEnrollment; native_pending?:NativeTicket; native_warnings?:string[] }
export type DecisionForm = 'capability'|'always-on'|'hook'|'mcp-server'|'package-tool'|'command'|'dropped';
export interface ProjectInput { id:string; url:string|null; pin:string; release:string|null; commit:string|null; license:string|null; paths:string[]; became:Record<DecisionForm,number> }
export interface ProjectDecision { source:string; content:string; form:DecisionForm; targets:string[]; reason:string }
export interface ProjectRecord { id:string; date:string; subjects:string[]; text:string; author:'mukade'|'you'; binding:boolean }
export interface ProjectRun { id:string; time:string; version:string; status:'completed'|'cancelled'|'failed'; budget_usd:number|null; cost_usd:number|null; engine:string|null; operation?:string; pins:Record<string,string>; changelog:string }
/** One capability and one documented example as the guide's data model carries them (`guide_data`): the keys the graph reads are its own to name. */
export interface GraphCapability { id:string; title:string; [key:string]:unknown }
export interface GraphExample { [key:string]:unknown }
/** What the action `project {id}` returns: `mukade factory project info` of the file as it is. */
export interface ProjectInfo extends FactoryVersions { project:ProjectMeta; plugin:{name:string;slug:string;version:string;description:string}; inputs:ProjectInput[]; decisions:ProjectDecision[]; records:ProjectRecord[]; history:ProjectRun[]; changelog:string; prompts:{file:string;text:string}[]; instructions?:InstructionFile[]; system_prompt?:string; export_harnesses?:string[]; graph:{entries:{name:string;description:string;capabilities:string[]}[];capabilities:GraphCapability[];examples:GraphExample[]}; files:{part:string;path:string;detail:string}[]; digest:string }
/** One of the owner's Markdown files under `custom-instructions/` as `mukade factory project info` reads it: its path relative to that folder and its text. */
export interface InstructionFile { path:string; text:string }
/** The repository a project is published from: the https address, the branch and the prefix of its release tags. */
export type ProjectRepository = { url:string; branch:string; tag_prefix:string };
/** The changes of a project that an AI run makes (`project_job` `operation`), and the run that makes a new project. */
export type ChangeOperation = 'harmonize'|'add_input'|'remove_input'|'move_pin'|'instructions';
export type ProjectOperation = ChangeOperation|'create'|'rebuild';
/** How the version of a project moves after an AI run. */
export type VersionStep = 'patch'|'minor'|'major';
/** What a change of an instruction file says: the file written whole, or `text` null to remove it. */
export type InstructionEdit = { path:string; text:string|null };
/** How one input's pin stands against its upstream (`project_updates`, from `mukade factory baseline`): `behind` names the newest release or commit in `upstream`. A `frozen` input stays frozen
 * whatever its upstream did: when that is at another commit, `upstream` names it and `upstream_commit` is the whole commit, which a Move pin can name. */
export interface ProjectUpdate { id:string; pin:string; pinned:string; upstream:string|null; upstream_commit?:string; status:'current'|'behind'|'frozen'|'drifted'|'unknown'|'error'; note:string }
/** What `release_project` answers, the document `mukade factory project release` prints: where the file went (`repository` without a user name or a password, `branch`, `file`), the `version` and its `tag`,
 * whether a commit was `pushed` (false when the repository already holds this file) and which, whether it carries the release workflow (`initialized`), and `reason`: what happened, in a sentence
 * or two, then the command's warnings. */
export interface ProjectRelease { repository:string; branch:string; file:string; version:string; tag:string; pushed:boolean; commit:string|null; initialized:boolean; reason:string }
/** What `extract_project` answers, the document `mukade factory project extract` prints: the harness and the folders written (Hermes can have its server package beside it). */
export interface ProjectExtract { harness:string; folders:string[] }
/** The last update check of a project's inputs, for the file it was made on (`digest`). */
export interface ProjectUpdates { id:string; digest:string; inputs:ProjectUpdate[] }
