// Plugin list and review flow adapted from acaprino/muro v0.0.14 (Apache-2.0).
import * as React from 'react';
import {
  Button,
  Cluster,
  Column,
  Badge,
  Checkbox,
  Icon,
  Split,
  Text,
} from '@acaprino/sigrid/primitives';
import { Disclosure, Empty, Note, SearchField } from '@acaprino/sigrid/components';
import { Panel } from '@acaprino/sigrid/layout';
import { invoke, inTauri } from '../api.ts';
import type { Snapshot } from './types.ts';
import { filterPlugins, stamp, harnessWarnings, syncHeadline, unlisted } from './model.ts';
import { message, plural } from './format.ts';
import { useRegistry } from './registry.tsx';
import { useSync } from './useSync.tsx';
import { chipOf, nameList, noteOf, noteShown, WARNINGS_TITLE, type NoteTone } from './words.ts';
import { SyncTable } from './SyncTable.tsx';
import { ReviewSheet } from './ReviewSheet.tsx';
import { PluginDialog } from './PluginDialog.tsx';
import { AddPluginDialog } from './AddPluginDialog.tsx';
import { AddHarnessDialog } from './AddHarnessDialog.tsx';
import { Unlisted } from './Unlisted.tsx';

import { HarnessInspector } from './HarnessInspector.tsx';
import { registryWrite } from './registryWrite.ts';
import { useNotify } from '@acaprino/sigrid/shell';

function PluginStatus() {
  const { snapshot } = useRegistry();
  const { plan } = useSync();
  if (!snapshot) return null;
  const chip = chipOf(syncHeadline(snapshot, plan));
  return (
    <Cluster gap="sm">
      <Badge tone={TONE[chip.tone]}>{chip.text}</Badge>
      <Text variant="note">Last check · {stamp(snapshot.sync.last_check)}</Text>
      <Text variant="note">Last sync · {stamp(snapshot.sync.last_sync)}</Text>
    </Cluster>
  );
}

type LoginState = { supported: boolean; enabled: boolean; other?: boolean };
function StartAtLogin({ background }: { background: boolean }) {
  const [login, setLogin] = React.useState<LoginState>();
  const [pending, setPending] = React.useState(false);
  const notify = useNotify();
  const id = React.useId();
  React.useEffect(() => {
    if (inTauri) void invoke<LoginState>('plugin_login').then(setLogin).catch(e => notify(message(e), { kind: 'error' }));
  }, [notify]);
  if (!login?.supported || (!background && !login.enabled)) return null;
  if (login.other) return <Text variant="note">Another copy of Mukade is registered to start with Windows.</Text>;
  return <Checkbox id={id} label="Start this copy of Mukade in the system tray when I sign in to Windows"
    checked={login.enabled} disabled={pending} onCheckedChange={on => {
      setPending(true);
      void invoke<LoginState>('plugin_login', { enabled: on === true }).then(setLogin)
        .catch(e => notify(message(e), { kind: 'error' })).finally(() => setPending(false));
    }} />;
}

export type SyncEntry = { pluginId: string } | { source: string; name: string };
/** The plugins to keep up to date and where: what the last check found and what to do about it, then the list, then how it syncs by itself. */
export function Library({ field, entry, onEntered }: { entry?: SyncEntry; onEntered(): void; field: React.RefObject<HTMLInputElement | null> }) {
  const { snapshot, reload, request } = useRegistry();
  const { plan, adopt, busy } = useSync();
  const notify = useNotify();
  const [saving, setSaving] = React.useState(false);
  const [query, setQuery] = React.useState('');
  const [harness, setHarness] = React.useState<string | null>(null);
  const openHarness = (id: string) => setHarness(id);
  const [plugin, setPlugin] = React.useState<{ id: string; open: boolean } | null>(null);
  const pluginOpener = React.useRef<HTMLElement | null>(null);
  const [addingPlugin, setAddingPlugin] = React.useState(false);
  const [project, setProject] = React.useState<{ source: string; name: string }>();
  React.useEffect(() => {
    if (!entry || !snapshot) return;
    if ('pluginId' in entry) setPlugin({ id: entry.pluginId, open: true });
    else { setProject(entry); setAddingPlugin(true); }
    onEntered();
  }, [entry, snapshot, onEntered]);
  const [addingHarness, setAddingHarness] = React.useState(false);
  const checkId = React.useId();
  React.useEffect(() => {
    void reload();
  }, [reload]);
  if (!snapshot) return null;
  const { plugins, targets, settings, revision } = snapshot.registry;
  const rows = filterPlugins(plugins, query, 'all', snapshot, plan);
  const outsideList = unlisted(snapshot, plan);
  async function setAutomatic(checked: boolean, background = !!settings.background_sync, switches: Record<string, boolean> = {}) {
    setSaving(true);
    try {
      adopt(await registryWrite(request, revision, 'settings', { auto_sync: checked, background_sync: checked && background, ...switches }), { replan: false });
    } catch (e) {
      notify(message(e), { kind: 'error' });
      await reload();
    } finally {
      setSaving(false);
    }
  }
  const options = [
    settings.auto_install_update !== false && 'installs updates',
    settings.auto_restore !== false && 'restores copies',
    settings.watch_local && 'watches files',
    settings.background_sync && 'in the tray',
  ].filter(Boolean);
  const addPlugin = () => { setProject(undefined); setAddingPlugin(true); };
  return (
    <Panel
      title="Library"
      subtitle={`${rows.length === plugins.length ? '' : `${rows.length} of `}${plural(plugins.length, 'plugin')} · ${plural(targets.length, 'harness', 'harnesses')}`}
      actions={(
        <Cluster gap="sm">
          <Button variant="outline" size="sm" onClick={() => setAddingHarness(true)}><Icon name="plus" />Add harness</Button>
          <Button variant="outline" size="sm" onClick={addPlugin}><Icon name="plus" />Add plugin</Button>
        </Cluster>
      )}
      tools={<SearchField ref={field} aria-label="Filter plugins" placeholder="Filter by plugin or source" value={query} onValueChange={setQuery} />}
    >
      <Column gap="lg" pad="lg">
        {targets.length || plugins.length ? <Split><PluginStatus /><SyncActions /></Split> : null}
        <Column gap="md" aria-live="polite">
          <Found snapshot={snapshot} />
        </Column>
        {settings.removal_policy === 'immediate' || settings.removal_policy === 'remove' ? (
          <Cluster gap="sm">
            <Text variant="note">{settings.removal_policy === 'immediate' ? 'Sync can automatically remove unlisted plugins on opted-in profiles.' : 'Unlisted plugins are proposed for removal on opted-in profiles.'}</Text>
            <Button size="sm" variant="outline" disabled={saving || busy} onAction={async () => {
              try { adopt(await registryWrite(request, revision, 'set_removal_policy', { mode: 'keep' })); }
              catch (e) { notify(message(e), { kind: 'error' }); await reload(); }
            }}>Keep unlisted plugins</Button>
          </Cluster>
        ) : null}
        {rows.length ? (
          <SyncTable
            rows={rows}
            snapshot={snapshot}
            onOpenPlugin={(id, opener) => {
              pluginOpener.current = opener;
              setPlugin({ id, open: true });
            }}
            onOpenHarness={openHarness}
          />
        ) : plugins.length ? (
          <Empty title="No matching plugins" description="Try another plugin or source." action={<Button variant="outline" onClick={() => setQuery('')}>Show all plugins</Button>} />
        ) : !targets.length ? (
          <Empty title="First, add a harness" description="Choose the coding agent to keep up to date. Then add the plugins you want on it."
            action={<Button onClick={() => setAddingHarness(true)}><Icon name="plus" />Add harness</Button>} />
        ) : (
          <Empty title="Now add a plugin" description={`${nameList(targets.map(t => t.name))} ${targets.length > 1 ? 'are' : 'is'} ready. Take a plugin from a Git repository, a store or a folder on this computer.`}
            action={<Button onClick={addPlugin}><Icon name="plus" />Add plugin</Button>} />
        )}
        {!rows.length && targets.length ? (
          <Cluster justify="center">
            {targets.map(t => (
              <Button key={t.id} variant="outline" size="sm" onClick={() => openHarness(t.id)}>
                {t.name}
              </Button>
            ))}
          </Cluster>
        ) : null}
        {plugins.length && !targets.length ? <Text variant="note">Add a harness to install the plugins in your list.</Text> : null}
        {outsideList.length ? <Unlisted snapshot={snapshot} items={outsideList} /> : null}
        {targets.length || plugins.length || settings.auto_sync ? (
          <Disclosure label="Automatic sync" summaryWhen="always" summary={settings.auto_sync ? ['On, every hour', ...options].join(' · ') : 'Off'}>
            <Column gap="sm">
              <Checkbox
                id={checkId}
                label="Sync my list on startup and every hour while Mukade is open"
                checked={settings.auto_sync}
                disabled={saving || busy}
                onCheckedChange={on => void setAutomatic(on === true)}
              />
              {settings.auto_sync ? (
                <>
                  <Checkbox id={checkId + '-updates'} label="Install and update selected plugins"
                    checked={settings.auto_install_update !== false} disabled={saving || busy}
                    onCheckedChange={on => void setAutomatic(true, undefined, { auto_install_update: on === true })} />
                  <Checkbox id={checkId + '-restore'} label="Restore missing or disabled managed copies"
                    checked={settings.auto_restore !== false} disabled={saving || busy}
                    onCheckedChange={on => void setAutomatic(true, undefined, { auto_restore: on === true })} />
                  <Checkbox id={checkId + '-watch'} label="Also sync when local .mp files or harness settings change"
                    checked={!!settings.watch_local} disabled={saving || busy}
                    onCheckedChange={on => void setAutomatic(true, undefined, { watch_local: on === true })} />
                  <Checkbox id={checkId + '-tray'} label="Keep syncing in the system tray when I close the window. Use Quit Mukade to stop."
                    checked={!!settings.background_sync} disabled={saving || busy} onCheckedChange={on => void setAutomatic(true, on === true)} />
                </>
              ) : null}
              <StartAtLogin background={settings.auto_sync && !!settings.background_sync} />
            </Column>
          </Disclosure>
        ) : null}
      </Column>
      {harness ? (
        <HarnessInspector
          targetId={harness}
          open
          onOpenChange={open => {
            if (!open) setHarness(null);
          }}
        />
      ) : null}
      <ReviewSheet />
      {/* One dialog for each plugin opened: another row starts a dialog of its own, with nothing of the last one's form. */}
      {plugin ? (
        <PluginDialog
          key={plugin.id}
          pluginId={plugin.id}
          open={plugin.open}
          onOpenChange={open => setPlugin(p => (p ? { ...p, open } : p))}
          restoreFocusTo={pluginOpener}
        />
      ) : null}
      <AddPluginDialog project={project} open={addingPlugin} onOpenChange={setAddingPlugin} />
      <AddHarnessDialog open={addingHarness} onOpenChange={setAddingHarness} />
    </Panel>
  );
}

const TONE: Record<NoteTone, 'success' | 'info' | 'warning'> = { ok: 'success', info: 'info', warn: 'warning' };

function Found({ snapshot }: { snapshot: Snapshot }) {
  const sync = useSync();
  const state = snapshot.registry.targets.length || snapshot.registry.plugins.length ? syncNote(snapshot, sync) : null;
  const harness = harnessNote(snapshot),
    plan = planNote(snapshot, sync);
  if (!state && !harness && !plan) return null;
  return (
    <Column gap="md">
      {state}
      {harness}
      {plan}
    </Column>
  );
}

function syncNote(snapshot: Snapshot, sync: ReturnType<typeof useSync>): React.ReactNode {
  const note = noteOf(snapshot, sync.plan, { checking: sync.checking, progress: sync.progress });
  if (!noteShown(note) && !snapshot.registry.plugins.some(p => p.source_error)) return null;
  const nameOf = (id: string): string => snapshot.registry.plugins.find(p => p.id === id)?.name ?? id;
  const errors = sync.checking
    ? []
    : snapshot.registry.plugins.flatMap(p => (p.source_error ? [{ plugin_id: p.id, message: p.source_error }] : []));
  return (
    <Note
      id="sync-state"
      data-kind={note.kind}
      tone={note.tone ? TONE[note.tone] : 'info'}
      announce={false}
      title={<Text id="sync-state-title">{note.title}</Text>}
      items={
        errors.length
          ? errors.map(e => (
              <>
                <Text variant="strong">{nameOf(e.plugin_id)}</Text>: {e.message}
              </>
            ))
          : undefined
      }
    >
      <Text id="sync-state-text">{note.text}</Text>
    </Note>
  );
}

function harnessNote(snapshot: Snapshot): React.ReactNode {
  const warnings = harnessWarnings(snapshot);
  if (!warnings.length) return null;
  const names = [...new Set(warnings.map(w => w.target.name))];
  return (
    <Note
      id="harness-warnings"
      tone="warning"
      announce={false}
      title={
        <Text>
          {nameList(names)} {names.length > 1 ? 'hold' : 'holds'} {warnings.length > 1 ? 'entries' : 'an entry'} that cannot be loaded
        </Text>
      }
      items={warnings.map(w => (
        <>
          <Text variant="strong">{w.target.name}</Text>: {w.message}
        </>
      ))}
    ></Note>
  );
}

function planNote(snapshot: Snapshot, sync: ReturnType<typeof useSync>): React.ReactNode {
  const rev = snapshot.registry.revision;
  const warnings =
    sync.plan && sync.plan.revision === rev
      ? (sync.plan.warnings ?? [])
      : snapshot.sync.revision === rev
        ? (snapshot.sync.warnings ?? [])
        : [];
  if (!warnings.length) return null;
  const [only, ...more] = warnings;
  return (
    <Note
      id="plan-warnings"
      tone="warning"
      announce={false}
      title={<Text>{WARNINGS_TITLE}</Text>}
      items={more.length ? warnings.map(message => <Text pre>{message}</Text>) : undefined}
    >
      {more.length ? null : <Text pre>{only}</Text>}
    </Note>
  );
}

function SyncActions() {
  const { snapshot } = useRegistry();
  const sync = useSync();
  // The button whose request runs, so it says it waits and keeps the focus.
  const [pressed, setPressed] = React.useState<'review' | 'apply' | null>(null);
  // The words of Apply all while it runs: the note no longer says changes then.
  const allLabel = React.useRef('');
  if (!snapshot) return null;
  const note = noteOf(snapshot, sync.plan, { checking: sync.checking, progress: sync.progress });
  const headline = syncHeadline(snapshot, sync.plan);
  const hasReplacements = Boolean(headline.byKind.replace);
  if (note.kind === 'changes') {
    allLabel.current = `${hasReplacements ? 'Review' : 'Apply all'} ${plural(headline.operations, 'change')}`;
  }
  const review =
    !hasReplacements && (note.kind === 'changes' || note.kind === 'blocked' || (note.kind === 'sources' && headline.blockers > 0));
  const applyAll = note.kind === 'changes' || pressed === 'apply';

  async function run(which: 'review' | 'apply', work: () => Promise<void>): Promise<void> {
    setPressed(which);
    try {
      await work();
    } finally {
      setPressed(null);
    }
  }

  // With no harness there is nothing to check: the page's one step is to add one (Sync above). With no plugin a check is possible (it reads what is installed) and is not the next step.
  if (!snapshot.registry.targets.length && !snapshot.registry.plugins.length) return null;
  const lead = note.lead && snapshot.registry.plugins.length > 0;
  return (
    <Cluster justify="end">
      <Button
        variant={lead ? 'default' : 'outline'}
        loading={sync.checking}
        disabled={sync.busy && !sync.checking}
        onClick={() => void sync.check()}
      >
        <Icon name="refresh" />
        Check now
      </Button>
      {review || pressed === 'review' ? (
        <Button
          variant="outline"
          loading={pressed === 'review'}
          disabled={sync.busy && pressed !== 'review'}
          onClick={() => void run('review', () => sync.openReview())}
        >
          Review
        </Button>
      ) : null}
      {applyAll ? (
        <Button
          variant="default"
          loading={pressed === 'apply'}
          disabled={sync.busy && pressed !== 'apply'}
          onClick={() => void run('apply', () => sync.applyAll())}
        >
          {allLabel.current}
        </Button>
      ) : null}
    </Cluster>
  );
}
