import type { InstallationRecord } from './finder.ts';

export const labels = {
  install: 'Install', update: 'Update', repair: 'Repair', clean: 'Clean', reset: 'Reset',
  portable: 'Create portable copy', rollback: 'Roll back', uninstall: 'Uninstall', recover: 'Recover reset',
};
export type Action = keyof typeof labels;

export interface Operation {
  action: Exclude<Action, 'portable'>;
  target: string;
  portable?: string;
  method?: string;
  version?: string;
  deep?: boolean;
  confirm?: string;
}

export interface Review {
  id: string;
  applied: boolean;
  plan: {
    action: string;
    home: string;
    source: string;
    folder: string | null;
    method: string;
    version: string | null;
    requested_version: string | null;
    steps: string[];
    warnings: string[];
    bytes: number;
    executable: string | null;
  };
}

export interface Entry {
  at: number;
  target: string;
  action: string;
  state: string;
  detail: string;
  home: string;
}

export function actionsFor(item: InstallationRecord): Action[] {
  if (item.bundled || item.marker_error || item.origin === 'mukade_sandbox' || item.status === 'missing') return [];
  if (item.interrupted_operation?.includes('interrupted reset')) return ['recover'];
  const actions: Action[] = [];
  if (item.status === 'not_found') actions.push('install');
  const managed = ['npm', 'native', 'standalone', 'script', 'winget', 'portable'].includes(item.method);
  if (managed && item.executable) actions.push('update', 'repair');
  if (item.kind === 'portable') {
    if (!item.executable) actions.push('repair');
    actions.push('rollback');
  }
  if (item.home.exists) {
    actions.push('clean');
    if (!['hermes', 'deepseek_harness'].includes(item.harness) && !(item.harness === 'pi' && !managed)) actions.push('reset');
  }
  if (item.kind === 'system' && !['hermes', 'antigravity'].includes(item.harness)) actions.push('portable');
  if (managed && item.status !== 'not_found') actions.push('uninstall');
  return actions;
}

export function installMethods(id: string, windows: boolean): string[] {
  switch (id) {
    case 'claude_code': return ['native', 'npm'];
    case 'codex': return ['standalone', 'npm'];
    case 'opencode': return windows ? ['npm'] : ['npm', 'script'];
    case 'antigravity': return windows ? ['script', 'winget'] : ['script'];
    case 'hermes': return ['script'];
    default: return ['npm'];
  }
}

export function requestFor(item: InstallationRecord, choice: Action, method: string, version: string, folder: string): Operation {
  const request: Operation = { action: choice === 'portable' ? 'install' : choice, target: choice === 'recover' ? item.harness : item.target };
  if (choice === 'portable') request.portable = folder.trim();
  if (choice === 'install') request.method = method;
  if (['install', 'portable', 'update'].includes(choice) && version.trim()) request.version = version.trim();
  return request;
}
