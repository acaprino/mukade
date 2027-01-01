// The same named options are resolved again by Vago against the actual installation.
// This module only assembles a preview and local preferences, never a shell command.
import catalog from '../../../crates/vago-core/catalog/launch.json' with { type: 'json' };
import { isInstalled, type InstallationRecord } from './finder.ts';
import { pathKey } from './state.ts';
import type { Installation } from './types.ts';

export interface LaunchFlag { id: string; args: string[]; label: string; mode?: boolean; risk?: boolean }
export interface LaunchSpec { id: string; name: string; command: string[]; flags: LaunchFlag[] }
export const launches: LaunchSpec[] = catalog;
export interface Visit { harness: string; cwd: string; at: number }
export interface LaunchPreferences {
  history: Visit[];
  defaults: Record<string, string[]>;
  targets: Record<string, string>;
}

const limit = 20;
const storageKey = 'mukade.quickLaunch.v1';

export function runnable(copy: InstallationRecord): boolean {
  return launches.some(spec => spec.id === copy.harness) && isInstalled(copy) && Boolean(copy.executable)
    && !copy.bundled && copy.origin !== 'mukade_sandbox' && !copy.marker_error && !copy.interrupted_operation
    && Boolean(copy.home.path) && !copy.home.conflicts.length && !copy.home.unreadable_sources?.length;
}

/** Never silently replace a copy or harness explicitly requested by a shortcut or an inspector. */
export function initialCopy(copies: InstallationRecord[], saved: LaunchPreferences, harness?: string, target?: string) {
  if (target) return copies.find(copy => copy.target === target);
  const recent = saved.history.find(visit => copies.some(copy => copy.harness === visit.harness));
  const id = harness ?? recent?.harness ?? copies[0]?.harness;
  const matching = copies.filter(copy => copy.harness === id);
  return matching.find(copy => copy.target === saved.targets[copy.harness])
    ?? matching.find(copy => copy.active) ?? matching[0];
}

/** Filter before merging so the same path can have a different rank for each harness. */
export function recentFolders(installs: Installation[], history: Visit[], harness?: string): string[] {
  const visits = history.filter(visit => !harness || harness === visit.harness);
  for (const item of installs) {
    if (!harness || item.harness === harness) {
      for (const folder of item.recent_folders ?? []) visits.push({ ...folder, harness: item.harness });
    }
  }
  const paths = new Map<string, string>();
  for (const { cwd } of visits.sort((a, b) => b.at - a.at)) {
    if (!cwd.trim()) continue;
    const key = pathKey(cwd);
    if (!paths.has(key)) paths.set(key, cwd);
    if (paths.size >= limit) break;
  }
  return [...paths.values()];
}

export function recordLaunch(saved: LaunchPreferences, copy: InstallationRecord, cwd: string, at = Date.now()): LaunchPreferences {
  const { harness, target } = copy;
  const key = pathKey(cwd);
  let kept = 1;
  const rest = saved.history.filter(visit =>
    visit.harness !== harness || (pathKey(visit.cwd) !== key && kept++ < limit));
  return {
    ...saved, history: [{ harness, cwd, at }, ...rest],
    targets: { ...saved.targets, [harness]: target },
  };
}

/** A corrupted or obsolete preference must never enable a different permission mode. */
export function selectedFlags(spec: LaunchSpec, ids: unknown): LaunchFlag[] {
  if (!Array.isArray(ids)) return [];
  const selected = spec.flags.filter(flag => ids.includes(flag.id));
  return selected.length === ids.length && selected.filter(flag => flag.mode).length <= 1 ? selected : [];
}

export function readLaunchPreferences(): LaunchPreferences {
  const saved: LaunchPreferences = { history: [], defaults: {}, targets: {} };
  try {
    const data = JSON.parse(localStorage.getItem(storageKey) ?? '{}');
    for (const spec of launches) {
      const flags = selectedFlags(spec, data?.defaults?.[spec.id]);
      if (flags.length) saved.defaults[spec.id] = flags.map(flag => flag.id);
      const target = data?.targets?.[spec.id];
      if (typeof target === 'string') saved.targets[spec.id] = target;
    }
    if (Array.isArray(data?.history)) {
      saved.history = data.history.filter((visit: Visit) =>
        launches.some(spec => spec.id === visit?.harness) && typeof visit.cwd === 'string'
        && visit.cwd.trim() && Number.isFinite(visit.at)).slice(0, limit * launches.length);
    }
  } catch { /* No saved preferences in private storage or an unreadable entry. */ }
  return saved;
}

export function saveLaunchPreferences(saved: LaunchPreferences): boolean {
  try {
    localStorage.setItem(storageKey, JSON.stringify(saved));
    return true;
  } catch { return false; }
}
