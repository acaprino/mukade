// The harness finder (`vago`, the command line beside the window): what `vago list`, `vago describe` and `vago scan` answer with
// `--json`, and what the Harnesses page reads from it. It came with Vago's window. No screen here.

import { pathKey } from './state.ts';
import type { HarnessView } from './types.ts';

export interface CliIdentity {
  readonly name: string;
  readonly version: string;
  readonly target: string;
}

export interface FinderStartup {
  readonly cli_path: string;
  readonly identity: CliIdentity;
}

export interface ExecutableRef {
  readonly path: string;
}

export interface HomeConflict {
  readonly source: string;
  readonly path: string;
}

export interface ResolvedHome {
  readonly path: string | null;
  readonly source: string;
  readonly conflicts: readonly HomeConflict[];
  readonly unreadable_sources?: readonly string[];
  readonly exists: boolean;
  readonly size_bytes: number;
  readonly size_approximate?: boolean;
  readonly login_present: boolean;
  readonly login_note?: string | null;
}

export interface ResolvedConfig {
  readonly path: string | null;
  readonly source: string;
  readonly default: boolean;
}

export interface InstallationRecord {
  readonly target: string;
  readonly harness: string;
  readonly display: string;
  readonly kind: 'system' | 'portable';
  readonly bundled: boolean;
  readonly method: string;
  readonly name: string;
  readonly folder: string | null;
  readonly executable: ExecutableRef | null;
  readonly version: string | null;
  readonly latest_version?: string | null;
  readonly home: ResolvedHome;
  readonly config: ResolvedConfig | null;
  readonly active: boolean;
  readonly status: string;
  readonly origin: string;
  readonly moved: boolean;
  readonly old_location?: string | null;
  readonly interrupted_operation?: string | null;
  readonly marker_error?: string | null;
}

export interface CopyList {
  readonly schema: string;
  readonly installations: readonly InstallationRecord[];
  readonly warnings?: readonly string[];
  readonly update_errors?: Readonly<Record<string, string>>;
}

export interface HomePart {
  readonly path: string;
  readonly kind: string;
  readonly disposable: boolean;
  readonly verified: boolean;
  readonly exists: boolean;
  readonly size_bytes: number;
  readonly size_approximate?: boolean;
}

export interface CoTenant {
  readonly name: string;
  readonly present: boolean;
  readonly impact: string;
  readonly size_bytes?: number | null;
}

export interface ServiceStatus {
  readonly name: string;
  readonly running: boolean;
  readonly pid?: number | null;
  readonly stop_command?: string | null;
}

export interface HomeInspection {
  readonly parts: readonly HomePart[];
  readonly credential_overrides: readonly string[];
  readonly co_tenants: readonly CoTenant[];
  readonly services: readonly ServiceStatus[];
  readonly outside_writes: readonly string[];
  readonly hermes_profiles?: readonly string[];
  readonly hermes_active_profile?: string | null;
}

export interface InstallationDescription {
  readonly schema: string;
  readonly installation: InstallationRecord;
  readonly inspection: HomeInspection;
  readonly versions_kept?: readonly string[];
  readonly moved_recovery?: string | null;
  readonly sharing_home_with?: readonly string[];
}

export interface ScannedPortable {
  readonly origin: string;
  readonly harness: string;
  readonly name: string;
  readonly folder: string;
  readonly home: string;
  readonly version: string | null;
  readonly moved: boolean;
}

export interface ForgetReport {
  readonly schema: string;
  readonly forgotten: readonly { readonly folder: string; readonly name?: string | null }[];
  readonly registry_path?: string | null;
}

export interface ScanReport {
  readonly schema: string;
  readonly scanned_folders: readonly string[];
  readonly found: readonly ScannedPortable[];
  readonly added: number;
  readonly registry_path: string | null;
  readonly warnings?: readonly string[];
}

export function mergeInspectorRecord(
  record: InstallationRecord | null,
  description: InstallationDescription | null,
): InstallationRecord | null {
  if (!description) return record;
  if (!record || record.target !== description.installation.target) {
    return description.installation;
  }
  return {
    ...description.installation,
    latest_version: record.latest_version ?? description.installation.latest_version,
    marker_error: record.marker_error ?? description.installation.marker_error,
  };
}

/** Orders two versions by their numeric parts (`v` prefix ignored); a pre-release comes before its release. */
export function compareVersions(a: string, b: string): number {
  const parse = (version: string) => {
    const [core = '', pre = ''] = version.trim().replace(/^v/i, '').split(/-(.*)/s);
    return { parts: core.split('.').map((part) => Number.parseInt(part, 10) || 0), pre };
  };
  const left = parse(a);
  const right = parse(b);
  for (let i = 0; i < Math.max(left.parts.length, right.parts.length); i += 1) {
    const diff = (left.parts[i] ?? 0) - (right.parts[i] ?? 0);
    if (diff !== 0) return diff;
  }
  if (left.pre === right.pre) return 0;
  if (!left.pre) return 1;
  if (!right.pre) return -1;
  return left.pre.localeCompare(right.pre, undefined, { numeric: true });
}

export function hasUpdateAvailable(record: InstallationRecord): boolean {
  return Boolean(
    record.version
    && record.latest_version
    && compareVersions(record.version, record.latest_version) < 0,
  );
}

/** A list read without the feeds keeps, harness by harness, the latest version the last check read. */
export function keepLatestVersions(
  next: readonly InstallationRecord[],
  previous: readonly InstallationRecord[],
): InstallationRecord[] {
  const latest = new Map<string, string>();
  for (const record of previous) if (record.latest_version) latest.set(record.harness, record.latest_version);
  return next.map((record) => {
    const known = latest.get(record.harness);
    return record.latest_version || !known ? record : { ...record, latest_version: known };
  });
}

/** The feed errors that matter to the person: those of a harness with a copy on this computer. */
export function feedErrorsOfCopies(
  errors: Readonly<Record<string, string>>,
  records: readonly InstallationRecord[],
): Record<string, string> {
  const withCopy = new Set(records.filter((record) => record.status !== 'not_found').map((record) => record.harness));
  return Object.fromEntries(Object.entries(errors).filter(([harness]) => withCopy.has(harness)));
}

/** Whether a record is drawn: a copy of the program, or the home a program left behind (Vago's «Home only»). */
export function isListed(record: InstallationRecord): boolean {
  return record.status !== 'not_found' || record.home.exists || record.home.conflicts.length > 0;
}

/** A copy that runs: installed, running or shadowed by another on PATH. */
export function isInstalled(record: InstallationRecord): boolean {
  return record.status === 'ok' || record.status === 'running' || record.status === 'shadowed';
}

/** A copy that needs the person: broken or missing, moved, left locked, with an unreadable marker or homes that disagree. */
export function needsAttention(record: InstallationRecord): boolean {
  return record.status === 'broken' || record.status === 'missing' || record.moved || Boolean(record.interrupted_operation)
    || Boolean(record.marker_error) || record.home.conflicts.length > 0;
}

/** Whether `record` is the copy Mukade runs: its program is the binary Mukade resolved for the harness, with its links followed as
 *  `vago` follows them (a PATH entry is often a link). A binary that is not there runs nothing. */
export function isRunBy(record: InstallationRecord, harness: Pick<HarnessView, 'status' | 'binary' | 'resolved_binary'>): boolean {
  const binary = harness.status === 'unusable' ? undefined : harness.resolved_binary ?? harness.binary;
  return Boolean(binary && record.executable && pathKey(record.executable.path) === pathKey(binary));
}

/** The latest version upstream, when the last check found one newer than `version` (the binary Mukade runs); else null. */
export function updateOf(version: string | undefined, records: readonly InstallationRecord[]): string | null {
  const latest = records.find((record) => record.latest_version)?.latest_version;
  return version && latest && compareVersions(version, latest) < 0 ? latest : null;
}

export interface CopyGroup {
  readonly harness: string;
  readonly display: string;
  readonly records: InstallationRecord[];
}

/** The listed records of every harness outside `known`, one group per harness in the order `vago list` gives them; a copy whose
 *  harness the finder could not tell (a marker unread, a folder gone) is in «Other portable copies». */
export function groupCopies(records: readonly InstallationRecord[], known: ReadonlySet<string>): CopyGroup[] {
  const groups = new Map<string, CopyGroup>();
  for (const record of records) {
    if (known.has(record.harness) || !isListed(record)) continue;
    let group = groups.get(record.harness);
    if (!group) {
      group = { harness: record.harness, display: record.harness === 'unknown' ? 'Other portable copies' : record.display, records: [] };
      groups.set(record.harness, group);
    }
    group.records.push(record);
  }
  return [...groups.values()];
}

/** Whether a copy matches the filter of the page: its harness, name, target, method, status, origin, version, folder, program or home. */
export function matchesFilter(record: InstallationRecord, query: string): boolean {
  const words = query.trim().toLowerCase();
  if (!words) return true;
  return [
    record.display, record.harness, record.name, record.target, record.method, record.status, record.origin, record.version,
    record.folder, record.executable?.path, record.home.path,
  ].some((field) => field?.toLowerCase().includes(words));
}

/** What a scan of `place` says: what it registered, and the markers it skipped (an error, so it stays); nothing when it found
 *  neither. */
export function scanNotice(report: Pick<ScanReport, 'found' | 'added' | 'warnings'>, place: string): { text: string; error: boolean } | null {
  const said = registeredText(report.found.length, report.added, place);
  const warnings = report.warnings ?? [];
  if (warnings.length === 0) return said ? { text: said, error: false } : null;
  const skipped = `Skipped ${warnings.length} unreadable or incompatible portable marker${warnings.length === 1 ? '' : 's'}: ${warnings.join('; ')}`;
  return { text: said ? `${said}. ${skipped}` : skipped, error: true };
}

/** What a folder scan registered, in words; nothing when the folder holds no portable copy. */
export function registeredText(found: number, added: number, folder: string): string | null {
  if (found === 0) return null;
  const copies = `portable cop${found === 1 ? 'y' : 'ies'}`;
  if (added === 0) return `The ${found === 1 ? '' : `${found} `}${copies} in ${folder} ${found === 1 ? 'is' : 'are'} already listed`;
  return added === found ? `Registered ${found} ${copies} in ${folder}` : `Registered ${added} of ${found} ${copies} in ${folder}`;
}

export function shortPartName(partPath: string, homePath: string | null): string {
  if (homePath) {
    const normHome = homePath.replace(/[\\/]+$/, '');
    const windowsStyle = /^[A-Za-z]:/.test(normHome) || normHome.includes('\\');
    const comparePart = windowsStyle ? partPath.replace(/\\/g, '/').toLowerCase() : partPath;
    const compareHome = windowsStyle ? normHome.replace(/\\/g, '/').toLowerCase() : normHome;
    if (
      comparePart.startsWith(compareHome)
      && (comparePart.length === compareHome.length || comparePart[compareHome.length] === '/')
    ) {
      const rest = partPath.slice(normHome.length).replace(/^[\\/]+/, '');
      if (rest) return rest.replace(/\\/g, '/');
    }
  }
  const slash = Math.max(partPath.lastIndexOf('/'), partPath.lastIndexOf('\\'));
  return slash >= 0 ? partPath.slice(slash + 1) : partPath;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const kb = 1024;
  const mb = kb * 1024;
  const gb = mb * 1024;
  if (bytes >= gb) return `${(bytes / gb).toFixed(1)} GB`;
  if (bytes >= mb) return `${(bytes / mb).toFixed(1)} MB`;
  if (bytes >= kb) return `${(bytes / kb).toFixed(1)} KB`;
  return `${Math.round(bytes)} B`;
}

export function formatSize(bytes: number, approximate = false): string {
  const formatted = formatBytes(bytes);
  return approximate ? `≥ ${formatted}` : formatted;
}
