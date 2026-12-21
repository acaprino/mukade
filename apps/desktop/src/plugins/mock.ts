// Browser development only. No configuration or source is read from the machine.
import type { Operation, Plan, Plugin, Snapshot, Target } from './types.ts';

const pi: Target = { id: 'pi', name: 'Pi', harness: 'pi', root: '/example/.pi/agent', executable: 'pi', enabled: true };
const state: Snapshot = {
  registry: { schema: 1, revision: 0, plugins: [], targets: [], projects: [], settings: { auto_sync: false, ai: { engine: 'harness', harness: 'claude-code', harness_model: '', budget_usd: 0.5, api_base: 'https://api.openai.com/v1', model: '', api_key_env: 'MUKADE_API_KEY' } } },
  inventory: [],
  activity: [],
  sync: { last_check: null, last_sync: null, revision: null, pending: null, blockers: null, errors: null, targets: {} },
};
const { registry, sync } = state;
const now = () => String(Math.floor(Date.now() / 1000));
function plan(): Plan {
  const operations: Operation[] = [];
  for (const p of registry.plugins) {
    for (const t of registry.targets) {
      const inventory = state.inventory.find(i => i.target_id === t.id);
      if (!t.enabled || !p.targets.includes(t.id) || inventory?.plugins.some(item => item.registry_id === p.id)) continue;
      operations.push({
        target_id: t.id,
        plugin_id: p.id,
        name: p.name,
        kind: 'install',
        from_version: '',
        to_version: '1.0',
        reason: 'Missing desired distribution',
      });
    }
  }
  return { id: crypto.randomUUID(), revision: registry.revision, operations, blockers: [] };
}

export function previewPlugins(action: string, args: Record<string, unknown>) {
  const target = args.target as Target;
  const plugin = args.plugin as Plugin;
  const row = registry.plugins.find(p => p.id === args.id);
  switch (action) {
    case 'projects':
    case 'jobs': return [];
    case 'models': return { models: [] };
    case 'mcp_status': return { supported: false };
    case 'snapshot':
      return structuredClone(state);
    case 'discover':
      return [{ ...pi, config_root: pi.root, version: '1.0' }];
    case 'inspect_plugin_source': {
      const harnesses = [...new Set(['pi', 'codex', ...registry.targets.map(t => t.harness)])];
      return {
        plugins: [],
        harnesses,
        resolved: {
          upstream_version: '1.0',
          distributions: harnesses.map(harness => ({ harness, path: plugin.source, version: '1.0', origin: 'native' })),
        },
      };
    }
    case 'save_target':
      registry.targets = [...registry.targets.filter(t => t.id !== target.id), target];
      if (!state.inventory.some(i => i.target_id === target.id))
        state.inventory.push({ target_id: target.id, plugins: [], complete: true, supported: true, error: null });
      break;
    case 'remove_target':
      registry.targets = registry.targets.filter(t => t.id !== args.id);
      state.inventory = state.inventory.filter(i => i.target_id !== args.id);
      break;
    case 'save_plugin':
      registry.plugins = [...registry.plugins.filter(p => p.id !== plugin.id), plugin];
      break;
    case 'remove_plugin':
      registry.plugins = registry.plugins.filter(p => p.id !== args.id);
      break;
    case 'select_plugin_target':
      row?.targets.push(String(args.target_id));
      break;
    case 'resolve':
      if (row) {
        row.upstream_version = '1.0';
        row.distributions = [...new Set(['pi', 'codex', ...registry.targets.map(t => t.harness)])].map(harness => ({
          harness,
          path: row.source,
          version: '1.0',
          origin: 'native',
        }));
      }
      break;
    case 'set_removal_policy':
      registry.settings.removal_policy = 'keep';
      break;
    case 'settings':
      if (args.settings) {
        Object.assign(registry.settings.ai!, (args.settings as { ai: object }).ai);
        break;
      }
      if (typeof args.auto_install_update === 'boolean') registry.settings.auto_install_update = args.auto_install_update;
      if (typeof args.auto_restore === 'boolean') registry.settings.auto_restore = args.auto_restore;
      registry.settings.auto_sync = !!args.auto_sync;
      registry.settings.background_sync = !!args.background_sync;
      for (const option of ['watch_local', 'auto_install_update', 'auto_restore'] as const) {
        if (option in args) registry.settings[option] = !!args[option];
      }
      break;
    case 'plan': {
      const fresh = plan();
      fresh.operations = fresh.operations.filter(
        o => (!args.plugin_id || args.plugin_id === o.plugin_id) && (!args.target_id || args.target_id === o.target_id),
      );
      sync.plan = fresh;
      return structuredClone(fresh);
    }
    case 'check':
      sync.last_check = now();
      sync.plan = plan();
      return structuredClone({ snapshot: state, plan: sync.plan, errors: [] });
    case 'sync_now':
    case 'apply': {
      const work = (action === 'apply' && sync.plan ? sync.plan : plan()).operations;
      for (const op of work)
        state.inventory
          .find(i => i.target_id === op.target_id)
          ?.plugins.push({
            id: op.plugin_id,
            registry_id: op.plugin_id,
            name: op.name,
            version: op.to_version,
            path: '/example',
            managed: true,
          });
      sync.last_sync = sync.last_check = now();
      sync.plan = plan();
      return structuredClone({ ...state, applied: work.length });
    }
    default:
      throw new Error('Open the Mukade desktop application to run this action.');
  }
  registry.revision++;
  sync.plan = null;
  return structuredClone(state);
}
