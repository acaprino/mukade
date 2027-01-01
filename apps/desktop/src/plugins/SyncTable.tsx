// Whenever the container cannot hold the matrix without scrolling sideways or squeezing the Plugin column below a readable width (many harnesses, narrow window,
// or docked inspector), the same facts and per-harness actions reflow into cards: harnesses in a responsive grid above, and one card per plugin below.
import * as React from 'react';
import { NARROW, useMedia } from '@acaprino/sigrid';
import { Badge, Button, Cluster, Column, Grid, Icon, Split, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, Text } from '@acaprino/sigrid/primitives';
import type { Plan, Plugin, Snapshot, Target } from './types.ts';
import { cellState, harnessState, versionOf, type CellStatus } from './model.ts';
import { plainPath, plural } from './format.ts';
import { useSync } from './useSync.tsx';

/** The update policy of a plugin, as its row says it under the version. */
const POLICY: Record<string, string> = { stable: 'Latest release', pinned: 'Pinned version', head: 'Latest commit' };
/** "1 plugin not available", "2 plugins not available": selected for a harness they have no version for. */
const notAvailable = (n: number): string => `${plural(n, 'plugin')} not available`;
/** "1 plugin not ready", "2 plugins not ready": the current plan holds them back. */
const notReady = (n: number): string => `${plural(n, 'plugin')} not ready`;
/** "1 plugin turned off", "2 plugins turned off": installed, and switched off in the harness. */
const turnedOff = (n: number): string => `${plural(n, 'plugin')} turned off`;

/** Minimum width reserved for the Plugin column so plugin names and badges stay readable instead of collapsing under `TableCell grow`. */
const MIN_PLUGIN_COL = 240;
/** Minimum rendered Plugin cell width before the matrix gives way to the card layout. */
const CRUSHED_PLUGIN_COL = 220;
/** Estimated widths of the Version column and each compact harness column. */
const VERSION_COL = 115;
const HARNESS_COL = 155;
/** Hysteresis margin before switching back from cards to table so resizing near the boundary never flickers. */
const RECOVER_MARGIN = 24;

export interface SyncTableProps {
  rows: Plugin[];
  snapshot: Snapshot;
  /** A plugin's name was pressed: its dialog opens, and focus comes back to `opener` when it closes. */
  onOpenPlugin(pluginId: string, opener: HTMLElement | null): void;
  /** A harness's name was pressed: its inspector opens, and focus comes back to `opener` when it closes. */
  onOpenHarness(targetId: string, opener: HTMLElement | null): void;
}

/** Whether the matrix fits inside its host container without horizontal scrolling and without squeezing the Plugin column. */
function useTableFits(targetCount: number, layoutKey: string): {
  hostRef: React.RefObject<HTMLDivElement | null>;
  tableBoxRef: React.RefObject<HTMLDivElement | null>;
  showTable: boolean;
} {
  const narrow = useMedia(NARROW);
  const hostRef = React.useRef<HTMLDivElement | null>(null);
  const tableBoxRef = React.useRef<HTMLDivElement | null>(null);
  const [hostWidth, setHostWidth] = React.useState<number | null>(null);
  const [measuredNeed, setMeasuredNeed] = React.useState<{ key: string; width: number }>({ key: layoutKey, width: 0 });

  React.useLayoutEffect(() => {
    const el = hostRef.current;
    if (!el) return;
    const read = () => {
      const next = Math.floor(el.clientWidth);
      if (next > 0) setHostWidth(prev => (prev === next ? prev : next));
    };
    read();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(read);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const estimatedNeed = MIN_PLUGIN_COL + VERSION_COL + targetCount * HARNESS_COL;
  const activeNeed = measuredNeed.key === layoutKey ? measuredNeed.width : 0;
  const threshold = activeNeed > 0 ? Math.max(estimatedNeed, activeNeed) + RECOVER_MARGIN : estimatedNeed;
  const showTable = !narrow && (hostWidth === null ? targetCount <= 3 : hostWidth >= threshold);

  React.useLayoutEffect(() => {
    if (!showTable) return;
    const box = tableBoxRef.current;
    if (!box || box.clientWidth <= 0) return;
    const overflow = box.scrollWidth - box.clientWidth;
    const firstCell = box.querySelector<HTMLElement>('tbody tr td:first-child');
    const pluginWidth = firstCell ? firstCell.getBoundingClientRect().width : MIN_PLUGIN_COL;
    if (overflow > 1 || pluginWidth < CRUSHED_PLUGIN_COL) {
      const deficit = Math.max(overflow, 0) + Math.max(MIN_PLUGIN_COL - pluginWidth, 0);
      const needed = Math.ceil(box.clientWidth + Math.max(deficit, 1));
      setMeasuredNeed(prev => (prev.key === layoutKey && prev.width >= needed ? prev : { key: layoutKey, width: needed }));
    }
  }, [showTable, hostWidth, layoutKey]);

  return { hostRef, tableBoxRef, showTable };
}

/** Up and Down move to the row above or below, Home and End to the first and the last; the focus stays on the plugin names. */
function moveRowFocus(event: React.KeyboardEvent<HTMLElement>): void {
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
  const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>('[data-row-button]'));
  const at = buttons.findIndex(b => b === document.activeElement);
  if (at < 0) return;
  event.preventDefault();
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : Math.min(buttons.length - 1, Math.max(0, at + (event.key === 'ArrowDown' ? 1 : -1)));
  buttons[next]?.focus();
}

export function SyncTable({ rows: plugins, snapshot, onOpenPlugin, onOpenHarness }: SyncTableProps) {
  const sync = useSync();
  const { targets } = snapshot.registry;
  // The row that holds the tab stop: the last one focused, or the first.
  const [active, setActive] = React.useState<string | null>(null);
  const current = plugins.some(p => p.id === active) ? active : plugins[0]?.id ?? null;
  const layoutKey = `${targets.map(t => t.id).join(',')}|${plugins.length}|${sync.plan?.id ?? ''}|${snapshot.registry.revision}|${sync.resolvingSources.length}`;
  const { hostRef, tableBoxRef, showTable } = useTableFits(targets.length, layoutKey);

  return (
    <div ref={hostRef}>
      {showTable ? (
        <Table id="sync-table" containerRef={tableBoxRef} aria-label="Your plugins on your harnesses">
          <TableHeader>
            <TableRow>
              <TableHead><Text>Plugin</Text></TableHead>
              <TableHead><Text>Version</Text></TableHead>
              {targets.map(t => (
                <HarnessHead key={t.id} target={t} snapshot={snapshot} plan={sync.plan} onOpen={onOpenHarness} />
              ))}
            </TableRow>
          </TableHeader>
          <TableBody id="rows" onKeyDown={moveRowFocus}>
            {plugins.map(p => (
              <PluginRow key={p.id} plugin={p} targets={targets} snapshot={snapshot} plan={sync.plan} resolving={sync.resolvingSources.includes(p.id)} tabStop={p.id === current} onFocusRow={setActive} onOpen={onOpenPlugin} />
            ))}
          </TableBody>
        </Table>
      ) : (
        <SyncCards rows={plugins} snapshot={snapshot} plan={sync.plan} resolving={sync.resolvingSources} current={current} onFocusRow={setActive} onOpenPlugin={onOpenPlugin} onOpenHarness={onOpenHarness} />
      )}
    </div>
  );
}

/** The status badge and secondary count line shared by a harness column head and a harness card. */
function harnessSummary(target: Target, snapshot: Snapshot, plan: Plan | null): { line: React.ReactNode; extra: string } {
  const state = harnessState(target, snapshot, plan);
  // The plugins with nothing to install here, counted even where changes come first: Apply all leaves them out.
  const kinds = snapshot.registry.plugins.map(p => cellState(p, target, snapshot, plan).kind);
  const besides = (kind: string) => (state.kind === kind ? 0 : kinds.filter(k => k === kind).length);
  const held = besides('blocked'), missing = besides('unavailable');
  const extra = [held ? notReady(held) : '', missing ? notAvailable(missing) : ''].filter(Boolean).join(' · ');
  let line: React.ReactNode;
  switch (state.kind) {
    case 'paused':
      line = <Badge variant="outline"><Icon name="pause" />Paused</Badge>;
      break;
    case 'changes':
      line = <Badge tone="info">{plural(state.count, 'change')} waiting</Badge>;
      break;
    case 'blocked':
      line = <Badge tone="warning">{notReady(state.count)}</Badge>;
      break;
    case 'disabled':
      line = <Badge variant="outline">{turnedOff(state.count)}</Badge>;
      break;
    case 'not-checked':
      line = <Badge variant="outline" title="No check of your list has read this harness yet">Not checked</Badge>;
      break;
    case 'unavailable':
      line = <Badge variant="outline">{notAvailable(state.count)}</Badge>;
      break;
    case 'unscanned':
      line = <Text variant="muted">Not checked yet</Text>;
      break;
    case 'unknown':
      line = <Badge tone="warning">{state.count ? `${plural(state.count, 'plugin')} to check` : 'Cannot be read'}</Badge>;
      break;
    case 'source-error':
      line = <Badge tone="warning">{plural(state.count, 'source')} to check</Badge>;
      break;
    case 'unseen':
      line = <Text variant="strong">Check to see the changes</Text>;
      break;
    default:
      line = <Badge tone="success">In sync</Badge>;
  }
  return { line, extra };
}

interface HarnessHeadProps {
  target: Target;
  snapshot: Snapshot;
  plan: Plan | null;
  onOpen(targetId: string, opener: HTMLElement | null): void;
}

function HarnessHead({ target, snapshot, plan, onOpen }: HarnessHeadProps) {
  const { line, extra } = harnessSummary(target, snapshot, plan);
  return (
    <TableHead>
      <Column gap="xs" align="start">
        <Button variant="outline" size="sm" onClick={event => onOpen(target.id, event.currentTarget)} title={`Configure ${target.name} (${plainPath(target.root)})`}>
          <Text truncate>{target.name}</Text>
          <Icon name="sliders" />
        </Button>
        {line}
        {/* What else is on this harness, in one quiet line under its state: one badge per head, so the names stay on one line. */}
        {extra ? <Text variant="note">{extra}</Text> : null}
      </Column>
    </TableHead>
  );
}

const policyLine = (plugin: Plugin, commit: string): string =>
  `${plugin.policy !== 'stable' ? POLICY[plugin.policy] ?? '' : ''}${plugin.policy !== 'stable' && commit ? ' · ' : ''}${commit}`;

interface PluginRowProps {
  plugin: Plugin;
  targets: Target[];
  snapshot: Snapshot;
  plan: Plan | null;
  tabStop: boolean;
  resolving: boolean;
  onFocusRow(pluginId: string): void;
  onOpen(pluginId: string, opener: HTMLElement | null): void;
}

/** One plugin: its name (which opens it) and full source path, its latest version with inline refresh and update policy, and one cell per harness. */
function PluginRow({ plugin, targets, snapshot, plan, resolving, tabStop, onFocusRow, onOpen }: PluginRowProps) {
  const sync = useSync();
  const v = versionOf(plugin);
  const sub = policyLine(plugin, v.commit);
  return (
    <TableRow>
      <TableCell grow>
        <Column gap="xs">
          <Cluster gap="xs" wrap={false}>
            <Button
              variant="link"
              size="inline"
              data-row-button=""
              tabIndex={tabStop ? 0 : -1}
              onFocus={() => onFocusRow(plugin.id)}
              onClick={event => onOpen(plugin.id, event.currentTarget)}
            >
              <Text truncate>{plugin.name}</Text>
            </Button>
          </Cluster>
          <Text variant="note" mono truncate title={plugin.source}>{plugin.source}</Text>
          {plugin.targets.length ? null : <Text variant="note">No harness chosen: open it to choose</Text>}
        </Column>
      </TableCell>
      <TableCell>
        <Column gap="xs">
          <Cluster gap="xs" wrap={false}>
            <Text variant="strong" truncate role={resolving ? 'status' : undefined}>{resolving ? 'Checking source…' : v.version || 'Not checked'}</Text>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label={`Check ${plugin.name} for updates`}
              title="Check this source for updates"
              loading={resolving}
              disabled={sync.busy && !resolving}
              onClick={() => void sync.resolveOne(plugin.id)}
            >
              <Icon name="refresh" />
            </Button>
          </Cluster>
          {/* The policy only when it is not the default (the latest release), so the column holds one line. Neither line breaks: the column is as wide as its words. */}
          {sub ? <Text variant="note" truncate>{sub}</Text> : null}
        </Column>
      </TableCell>
      {targets.map(target => <TableCell key={target.id}>{resolving && target.enabled && plugin.targets.includes(target.id)
        ? <Text variant="muted">Checking builds…</Text>
        : <Cell state={cellState(plugin, target, snapshot, plan)} plugin={plugin} target={target} checked={harnessState(target, snapshot, plan).kind !== 'not-checked'} />}</TableCell>)}
    </TableRow>
  );
}

/** One plugin on one harness: the installed version, or the change a sync would make there, or why it cannot say. */
function Cell({ state, plugin, target, checked, showReason = false }: { state: CellStatus; plugin: Plugin; target: Target; checked: boolean; showReason?: boolean }) {
  let action: string;
  switch (state.kind) {
    // The tick says in sync, which only a check of this list can say: until then the installed version alone.
    case 'ok': return checked
      ? <Cluster gap="xs" wrap={false}><Text tone="success"><Icon name="check" /></Text><Text variant="strong">{state.to}</Text></Cluster>
      : <Text variant="soft" title={`${state.to} is installed on ${target.name}; no check of your list has compared it yet`}>{state.to}</Text>;
    case 'update': action = state.reason && state.from === state.to ? `Restore ${state.to}` : `Update ${state.from} → ${state.to}`; break;
    case 'replace': action = 'Review replacement'; break;
    case 'restore': action = 'Review Pi resources'; break;
    case 'install': action = `Install ${state.to}`; break;
    case 'reinstall': action = `Reinstall ${state.to}`; break;
    case 'activate': action = `Activate ${state.to}`; break;
    case 'remove': return <Badge tone="danger">Remove {state.from}</Badge>;
    case 'unavailable': return <Badge variant="outline" title={state.reason ?? `${plugin.name} has no version for ${target.name}`}>Not available</Badge>;
    case 'blocked': return showReason && state.reason
      ? <Column gap="xs" align="start"><Badge tone="warning">Not ready</Badge><Text variant="note">{state.reason}</Text></Column>
      : <Badge tone="warning" title={state.reason}>Not ready</Badge>;
    case 'disabled': return <Badge variant="outline" title={`${plugin.name} ${state.from} is installed on ${target.name} and turned off there`}>Turned off</Badge>;
    case 'source-error': return showReason && state.reason
      ? <Column gap="xs" align="start"><Badge tone="warning">Check plugin source</Badge><Text variant="note">{state.reason}</Text></Column>
      : <Badge tone="warning" title={state.reason}>Check plugin source</Badge>;
    case 'changes': action = `Review ${plural(state.count ?? 0, 'change')}`; break;
    case 'unscanned': action = 'Check installation'; break;
    case 'unknown': return <Text variant="muted">Unknown</Text>;
    case 'paused': return <Text variant="muted">Paused</Text>;
    default:
      if (state.from) {
        const version = state.from === 'Installed' ? '' : ' ' + state.from;
        return <Column gap="xs" align="start">
          <Text variant="note">Still installed{version}</Text>
          {!plugin.source_error && plugin.distributions.some(d => d.harness === target.harness && d.path)
            ? <CellAction label="Select for sync" state={state} plugin={plugin} target={target} /> : null}
        </Column>;
      }
      if (plugin.source_error || !plugin.distributions.some(d => d.harness === target.harness && d.path)) return <Text variant="muted" title="Not selected for this harness"><span aria-hidden="true">–</span><Text srOnly>Not selected</Text></Text>;
      action = 'Select for sync';
  }
  return <CellAction label={action} state={state} plugin={plugin} target={target} />;
}

function CellAction({ label, state, plugin, target }: { label: string; state: CellStatus; plugin: Plugin; target: Target }) {
  const sync = useSync();
  const [working, setWorking] = React.useState(false);
  async function run(opener: HTMLButtonElement): Promise<void> {
    const slot = opener.closest('td, [data-cell-slot]');
    const row = opener.closest('tr, [data-plugin-row]');
    setWorking(true);
    try {
      if (state.kind === 'none') await sync.selectTarget(plugin.id, target.id);
      else await sync.syncPlugin(plugin.id, target.id, state);
    } finally {
      setWorking(false);
      if (slot?.isConnected && !opener.isConnected && document.activeElement === document.body) {
        (slot.querySelector<HTMLButtonElement>('button') ?? row?.querySelector<HTMLButtonElement>('[data-row-button]'))?.focus();
      }
    }
  }
  return <Button variant="outline" size="sm" aria-label={`${label} · ${plugin.name} on ${target.name}`} loading={working} loadingText="Working…"
    disabled={sync.busy && !working} onClick={e => void run(e.currentTarget)}>{label}</Button>;
}

// ---------- the responsive card layout ----------

interface SyncCardsProps {
  rows: Plugin[];
  snapshot: Snapshot;
  plan: Plan | null;
  resolving: readonly string[];
  current: string | null;
  onFocusRow(pluginId: string): void;
  onOpenPlugin(pluginId: string, opener: HTMLElement | null): void;
  onOpenHarness(targetId: string, opener: HTMLElement | null): void;
}

function SyncCards({ rows: plugins, snapshot, plan, resolving, current, onFocusRow, onOpenPlugin, onOpenHarness }: SyncCardsProps) {
  const sync = useSync();
  const { targets } = snapshot.registry;
  return (
    <Column gap="lg">
      <Grid as="ul" min="sm" gap="sm" aria-label="Your harnesses">
        {targets.map(t => {
          const { line, extra } = harnessSummary(t, snapshot, plan);
          return (
            <Column key={t.id} as="li" pad="sm" gap="xs">
              <Split gap="xs">
                <Button variant="link" size="inline" onClick={event => onOpenHarness(t.id, event.currentTarget)} title={`Configure ${t.name} (${plainPath(t.root)})`}>
                  <Text truncate>{t.name}</Text>
                  <Icon name="sliders" />
                </Button>
                {line}
              </Split>
              <Text variant="note" mono truncate title={plainPath(t.root)}>{plainPath(t.root)}</Text>
              {extra ? <Text variant="note">{extra}</Text> : null}
            </Column>
          );
        })}
      </Grid>
      <Grid as="ul" min="lg" gap="md" aria-label="Your plugins on your harnesses" onKeyDown={moveRowFocus}>
        {plugins.map(p => {
          const v = versionOf(p), checking = resolving.includes(p.id), sub = policyLine(p, v.commit);
          return (
            <Column key={p.id} as="li" pad="sm" gap="sm" data-plugin-row="">
              <Column gap="xs">
                <Split gap="sm">
                  <Cluster gap="xs" wrap={false}>
                    <Button
                      variant="link"
                      size="inline"
                      data-row-button=""
                      tabIndex={p.id === current ? 0 : -1}
                      onFocus={() => onFocusRow(p.id)}
                      onClick={event => onOpenPlugin(p.id, event.currentTarget)}
                    >
                      <Text truncate>{p.name}</Text>
                    </Button>
                  </Cluster>
                  <Cluster gap="xs" wrap={false}>
                    <Text variant="strong" role={checking ? 'status' : undefined}>{checking ? 'Checking source…' : v.version || 'Not checked'}</Text>
                    {sub ? <Text variant="note">{sub}</Text> : null}
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      aria-label={`Check ${p.name} for updates`}
                      title="Check this source for updates"
                      loading={checking}
                      disabled={sync.busy && !checking}
                      onClick={() => void sync.resolveOne(p.id)}
                    >
                      <Icon name="refresh" />
                    </Button>
                  </Cluster>
                </Split>
                <Text variant="note" mono truncate title={p.source}>{p.source}</Text>
                {p.targets.length ? null : <Text variant="note">No harness chosen: open it to choose</Text>}
              </Column>
              <Grid min="sm" gap="sm">
                {targets.map(target => (
                  <Column key={target.id} gap="xs" align="start" data-cell-slot="">
                    <Text variant="caption">{target.name}</Text>
                    {checking && target.enabled && p.targets.includes(target.id)
                      ? <Text variant="muted">Checking builds…</Text>
                      : <Cell state={cellState(p, target, snapshot, plan)} plugin={p} target={target} checked={harnessState(target, snapshot, plan).kind !== 'not-checked'} showReason />}
                  </Column>
                ))}
              </Grid>
            </Column>
          );
        })}
      </Grid>
    </Column>
  );
}
