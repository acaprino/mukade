import * as React from 'react';
import { Badge, Button, Cluster, Column, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Heading, Icon, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, Text } from '@acaprino/sigrid/primitives';
import { Dialog, Empty } from '@acaprino/sigrid/components';
import { Panel } from '@acaprino/sigrid/layout';
import type { ProjectFile, ProjectInfo, ProjectSummary, Snapshot } from '../types.ts';
import { useRegistry } from '../registry.tsx';
import { useProject } from '../state/useProject.tsx';
import { useFocusKept, useNotify } from '@acaprino/sigrid/shell';
import { message, plural, unknownTo } from '../format.ts';
import { Workspace } from './project/Workspace.tsx';
import { DeleteDialog, atRevision, nameOf } from './project/write/DeleteDialog.tsx';
import { GatedButton, JobCard } from './project/write/JobCard.tsx';
import { busyReason, exporterUpgrade, pickProjectFile } from './project/write/jobs.ts';
import { NewProjectDialog } from './project/write/NewProjectDialog.tsx';
import { RebuildDialog } from './project/write/RebuildDialog.tsx';
import { useJobs } from './project/write/useJobs.tsx';
import { countsOf, nativeResult } from './project/lines.ts';

const fileOf = (path: string): string => path.split(/[\\/]/).pop() || path;
/** The saved list changes when a project's id or its archive path changes. */
const filesKey = (projects: readonly ProjectFile[]): string =>
  projects.map(p => JSON.stringify([p.id, p.path])).sort().join('\n');

/** The Projects section of Plugins: the package projects (.mp). The list reads `projects`, a project `project {id}`; a file is added through the
 * shell's file dialog (`pick_file`, then `open_project`) and taken off the list with `remove_project` (the entry only, never the file). A new project is made by an AI run
 * (`NewProjectDialog`, followed by the job card above the list) and a project is deleted, file and all, after asking (`DeleteDialog`). The open project is the
 * session's (`state/project.ts`): leaving the tab, or a reload, brings it back. */
export function Projects({ onAiSettings }: { onAiSettings(): void }) {
  const { request, snapshot, nativeCount } = useRegistry();
  const project = useProject();
  const leave = React.useRef(project.leave);
  leave.current = project.leave;
  React.useEffect(() => () => leave.current(), []);
  const openId = project.view?.id ?? null;
  const { settled } = useJobs();
  const { cache } = project;
  // The projects the registry lists: another window or the tray that adds or takes away a file moves them.
  const ids = filesKey(snapshot?.registry.projects ?? []);
  // The list the window last read, while nothing moved since: coming back to the tab reads nothing (each summary is a Python process).
  const kept = cache.list;
  const lastListRead = React.useRef<{ settled: number; ids: string } | null>(kept ? { settled: kept.settled, ids: kept.ids } : null);
  const [list, setList] = React.useState<ProjectSummary[] | null>(kept ? kept.rows : null);
  const [error, setError] = React.useState<string | null>(null);
  const listRequest = React.useRef(0);
  const keep = React.useCallback((rows: ProjectSummary[]) => {
    const at = lastListRead.current;
    cache.list = at ? { ...at, rows } : null;
  }, [cache]);
  const loadList = React.useCallback(async (): Promise<void> => {
    const reading = ++listRequest.current;
    lastListRead.current = { settled, ids };
    setError(null);
    try {
      const rows = await request<ProjectSummary[]>('projects');
      if (reading !== listRequest.current) return;
      const shown = Array.isArray(rows) ? rows : [];
      keep(shown);
      setList(shown);
    } catch (e) { if (reading === listRequest.current) setError(message(e)); }
  }, [request, settled, ids, keep]);
  // Leaving the place drops an answer on its way: coming back reads again, unless the list kept is the one asked for.
  React.useEffect(() => () => {
    ++listRequest.current;
    lastListRead.current = cache.list ? { settled: cache.list.settled, ids: cache.list.ids } : null;
  }, [cache]);
  // Keep the last list ready for Back. A job or edit invalidates its summaries, but those reads
  // can wait until the list is visible instead of delaying the open project's own refresh.
  // The registry's projects moved since the last reading and the list does not show them as they are now: read again, once for each such move.
  const shown = list ? filesKey(list) : null;
  React.useEffect(() => {
    const at = lastListRead.current;
    if (openId === null && (at?.settled !== settled || (at.ids !== ids && shown !== ids))) void loadList();
  }, [openId, loadList, settled, ids, shown]);
  async function showOpened(added: ProjectSummary): Promise<void> {
    if (!list) return loadList();
    setList(rows => {
      const current = rows ?? [];
      const next = current.some(p => p.id === added.id)
        ? current.map(p => p.id === added.id ? added : p)
        : [...current, added];
      keep(next);
      return next;
    });
  }
  // Opening a project takes its button away, and closing one takes "All projects".
  useFocusKept(openId);
  const syncing = nativeCount > 0 && <Text as="p" variant="muted" role="status">Syncing project plugins in the background…</Text>;
  if (openId !== null) return <>{syncing}<OpenProject key={openId} id={openId} onUnlisted={() => {
    lastListRead.current = null;
    project.close();
  }} /></>;
  return <>{syncing}<ProjectList list={list} error={error} loadList={loadList} showOpened={showOpened} onAiSettings={onAiSettings} /></>;
}

// ---------- the list ----------
function ProjectList({ list, error, loadList, showOpened, onAiSettings }: {
  onAiSettings(): void;
  list: ProjectSummary[] | null;
  error: string | null;
  loadList(): Promise<void>;
  showOpened(project: ProjectSummary): Promise<void>;
}) {
  const { request, snapshot, adopt, reload, syncNative } = useRegistry();
  const project = useProject();
  const notify = useNotify();
  const { blocked, running } = useJobs();
  const [noPicker, setNoPicker] = React.useState(false);
  const [opening, setOpening] = React.useState<{ projectId?: string } | null>(null);
  const [making, setMaking] = React.useState(false);
  const [removal, setRemoval] = React.useState<{ open: boolean; target: ProjectSummary | null }>({ open: false, target: null });
  const [removing, setRemoving] = React.useState(false);
  const [deletion, setDeletion] = React.useState<{ open: boolean; target: ProjectSummary | null }>({ open: false, target: null });
  const [rebuilding, setRebuilding] = React.useState<{ open: boolean; target: ProjectSummary | null }>({ open: false, target: null });
  const newButton = React.useRef<HTMLButtonElement>(null);
  /** The heading of the list: where focus goes when the button it was on is gone (a project deleted) or off (a run started). */
  const heading = React.useRef<HTMLHeadingElement>(null);
  const latest = React.useRef(snapshot);
  latest.current = snapshot;
  // One AI run goes at a time: while one does, a new project is not offered, and the button says why.
  const busy = busyReason(running);

  async function openFile(expected?: ProjectSummary, listedPath?: string): Promise<void> {
    setOpening({ projectId: expected?.id });
    try {
      let path: string | null;
      try { path = listedPath ?? await pickProjectFile(request); }
      catch (e) {
        if (!unknownTo(e, 'pick_file')) throw e;
        setNoPicker(true);
        notify('This version of Mukade cannot open a file dialog yet.', { kind: 'error' });
        return;
      }
      if (!path) return;
      const added = await request<ProjectSummary>('open_project', { path, defer_native: true, ...(expected ? { expected_id: expected.id } : {}) });
      const alreadyListed = latest.current?.registry.projects?.some(project => project.id === added.id);
      if (added.relocated || !alreadyListed || added.native) void reload();
      if (project.cache.info?.id === added.id && project.cache.info.info.digest !== added.digest) project.cache.info = null;
      await showOpened(added);
      if (added.native_pending) {
        syncNative(added.native_pending, result => {
          notify(`${nameOf(added)} · ${nativeResult(result)}`, 'error' in result ? { kind: 'error' } : {});
        });
      } else if (added.native) {
        if ('error' in added.native) notify(nativeResult(added.native), { kind: 'error' });
        else notify(nativeResult(added.native));
      } else if (added.relocated) notify(`${nameOf(added)} linked to its new location.`);
      else if (!alreadyListed) notify(`${nameOf(added)} added to your list.`);
      if (listedPath) project.open(added.id);
      else if (expected) heading.current?.focus();
    } catch (e) { notify(message(e), { kind: 'error' }); }
    finally { setOpening(null); }
  }

  /** The entry goes, never the file. A save the service refuses because the registry moved behind the page's back is sent once more with the revision read again. */
  async function remove(p: ProjectSummary): Promise<void> {
    setRemoving(true);
    try {
      const saved = await atRevision(request, latest.current, adopt, revision => request<Snapshot>('remove_project', { id: p.id, revision }));
      setRemoval(r => ({ ...r, open: false }));
      adopt(saved);
      await loadList();
      notify(`${nameOf(p)} removed from your list.`);
    } catch (e) {
      setRemoval(r => ({ ...r, open: false }));
      notify(message(e), { kind: 'error' });
    } finally { setRemoving(false); }
  }

  const empty = list !== null && !list.length;
  const newProject = <Button variant={empty ? 'default' : 'outline'} size={empty ? undefined : 'sm'} ref={newButton} disabled={busy !== null} disabledReason={busy ?? undefined} onClick={() => setMaking(true)}><Icon name="plus" />New project…</Button>;
  const openButton = noPicker ? null : <Button variant="outline" size="sm" loading={opening !== null && !opening.projectId}
    disabled={!!opening?.projectId} loadingText="Opening the project file…" onClick={() => void openFile()}>Open project file…</Button>;
  let body: React.ReactNode;
  if (list === null && error) body = <Empty title="Could not read plugin projects" description={error} action={<Button variant="outline" onClick={() => void loadList()}>Try again</Button>} />;
  else if (list === null) body = <Text as="p" variant="muted" role="status">Reading the projects…</Text>;
  else if (!list.length) body = <Empty title="No plugin projects yet" description="Make one plugin out of several with an AI run, or open a .mp file to maintain an existing package. Workflows need no project." action={newProject} />;
  else body = (
    <Table aria-label="Plugin projects">
      <TableHeader>
        <TableRow>
          <TableHead>Project</TableHead>
          <TableHead aria-label="Actions" />
        </TableRow>
      </TableHeader>
      <TableBody>
        {list.map(p => (
          <ProjectRow
            key={p.id}
            p={p}
            busyReason={blocked(p.id)}
            deleteReason={blocked(p.id)}
            locate={p.missing && !noPicker ? (
              <Button variant="outline" size="sm" aria-label={`Locate file for ${nameOf(p)}`}
                loading={opening?.projectId === p.id} disabled={opening !== null && opening.projectId !== p.id}
                onClick={() => void openFile(p)}>Locate file…</Button>
            ) : null}
            opening={opening}
            onOpen={() => void openFile(p, p.path)}
            onRebuild={() => setRebuilding({ open: true, target: p })}
            onRemove={() => setRemoval({ open: true, target: p })}
            onDelete={() => setDeletion({ open: true, target: p })}
          />
        ))}
      </TableBody>
    </Table>
  );

  const asked = removal.target, installed = !!asked && !!snapshot?.registry.plugins.some(x => x.project === asked.id || x.native_project === asked.id);
  const rebuildTarget = rebuilding.target;
  return (
    <Panel title="Projects" subtitle={list?.length ? plural(list.length, 'project') : undefined} actions={(
      <Cluster gap="sm">
        <Button variant="ghost" size="sm" title="The assistant that makes and changes projects, and its budget" onClick={onAiSettings}><Icon name="sliders" />AI settings</Button>
        {openButton}
        {empty ? null : newProject}
      </Cluster>
    )}>
      <Column gap="md" pad="lg">
        <Heading ref={heading} tabIndex={-1} level={3} size="small">Package projects (.mp)</Heading>
        <Text variant="note">Opening a collection adds its original skills to the Library and installs them on enabled profiles.</Text>
        <JobCard projectId={null} />
        {body}
      </Column>
      <NewProjectDialog open={making} onOpenChange={setMaking} listed={list ?? []} restoreFocusTo={newButton} focusAfterStart={heading} />
      {rebuildTarget?.digest ? (
        <RebuildDialog
          id={rebuildTarget.id}
          info={{ ...rebuildTarget, digest: rebuildTarget.digest }}
          open={rebuilding.open}
          onOpenChange={open => setRebuilding(r => ({ ...r, open }))}
        />
      ) : null}
      <Dialog
        open={removal.open}
        onOpenChange={open => { if (!open && !removing) setRemoval(r => ({ ...r, open: false })); }}
        title={asked ? `Remove ${nameOf(asked)} from your list?` : 'Remove from your list?'}
        description={asked?.missing ? 'Remove the saved path from package projects. Sync manages the installed plugin separately.'
          : asked ? `The file stays at ${asked.path}. You can open it again.${installed ? ' Installed plugins stay in place. Sync will report the missing project until you reopen it.' : ''}` : undefined}
        footer={asked ? (
          <>
            <Button variant="outline" disabled={removing} onClick={() => setRemoval(r => ({ ...r, open: false }))}>Cancel</Button>
            <Button variant="destructive" loading={removing} onClick={() => void remove(asked)}>Remove {nameOf(asked)}</Button>
          </>
        ) : null}
      />
      {deletion.target ? (
        <DeleteDialog
          project={deletion.target}
          open={deletion.open}
          onOpenChange={open => setDeletion(d => ({ ...d, open }))}
          onDeleted={() => loadList()}
          focusAfter={heading}
        />
      ) : null}
    </Panel>
  );
}

/** One project file of the list: its name (which opens it), its version, its file and what it holds; or, for a file that cannot be read, why. What takes it away
 * ("Remove from list…", "Delete…") is in its More menu, not beside its name as the row's only buttons. "Delete…" is off while an AI run is changing the project
 * (`deleteReason` says why). */
function ProjectRow({ p, opening, busyReason: busy, deleteReason, locate, onOpen, onRebuild, onRemove, onDelete }: { p: ProjectSummary; opening: { projectId?: string } | null; busyReason: string | null; deleteReason: string | null; locate: React.ReactNode; onOpen: () => void; onRebuild: () => void; onRemove: () => void; onDelete: () => void }) {
  const name = nameOf(p), counts = countsOf(p);
  const notices = p.native && 'warnings' in p.native ? p.native.warnings : p.native_warnings;
  const upgrade = !p.error ? exporterUpgrade(p) : null;
  return (
    <TableRow>
      <TableCell grow>
        <Column gap="xs">
          <Cluster wrap={false}>
            {p.error
              ? <Text variant="strong" truncate title={p.path}>{fileOf(p.path)}</Text>
              : <Button variant="link" size="inline" loading={opening?.projectId === p.id} loadingText="Opening…" disabled={opening !== null && opening.projectId !== p.id} onClick={onOpen}><Text truncate>{name}</Text></Button>}
            {!p.error && p.plugin?.version ? <Text variant="note">{p.plugin.version}</Text> : null}
            {!p.error && upgrade?.builtWith ? <Text variant="note">· Mukade {upgrade.builtWith}</Text> : null}
            {p.error ? <Badge tone="danger">{p.missing ? 'File missing' : 'Cannot be read'}</Badge> : null}
            {upgrade?.needed ? <Badge tone="warning" title={`Re-export with ${upgrade.current ? `Mukade ${upgrade.current}` : 'this Mukade'} without AI or cost`}>Exporter update</Badge> : null}
          </Cluster>
          <Text variant="note" mono truncate title={p.path}>{p.path}</Text>
          {p.missing ? null : p.error ? <Text tone="danger">{p.error}</Text> : counts ? <Text variant="note">{counts}</Text> : null}
          {p.native && 'error' in p.native ? <Text tone="danger">{p.native.error}</Text> : null}
          {notices?.map((line, i) => <Text key={i} variant="note">{line}</Text>)}
        </Column>
      </TableCell>
      <TableCell align="end">
        <Cluster justify="end" wrap={false}>
          {locate}
          {upgrade?.needed && p.digest ? (
            <GatedButton off={busy} variant="outline" size="sm" onClick={onRebuild}><Icon name="refresh" />Rebuild (no AI)</GatedButton>
          ) : null}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon-sm" aria-label={`More for ${name}`}><Icon name="more" /></Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {!p.error && p.digest && p.export_harnesses?.length !== 0 ? (
                <DropdownMenuItem disabled={busy !== null} title={busy ?? undefined} onSelect={onRebuild}><Icon name="refresh" />Rebuild (no AI)…</DropdownMenuItem>
              ) : null}
              <DropdownMenuItem onSelect={onRemove}><Icon name="minus" />Remove from list…</DropdownMenuItem>
              {p.missing ? null : <DropdownMenuItem variant="destructive" disabled={deleteReason !== null} title={deleteReason ?? undefined} onSelect={onDelete}><Icon name="delete" />Delete…</DropdownMenuItem>}
            </DropdownMenuContent>
          </DropdownMenu>
        </Cluster>
      </TableCell>
    </TableRow>
  );
}

// ---------- the open project ----------
/** The open project, read from the service. An answer for a project that is no longer the open one is dropped; a failure says why, with Try again. */
function OpenProject({ id, onUnlisted }: { id: string; onUnlisted(): void }) {
  const { request } = useRegistry();
  const project = useProject();
  const { settled } = useJobs();
  const { cache } = project;
  const sendRef = React.useRef(request);
  sendRef.current = request;
  const [attempt, setAttempt] = React.useState(0);
  // The project as the window last read it, while no run or edit has ended since: opening it again, or coming back to the tab, reads nothing (a Python process).
  const kept = (): (ProjectInfo & { file: string }) | null => cache.info?.id === id && cache.info.settled === settled ? cache.info.info : null;
  const [read, setRead] = React.useState<{ info: (ProjectInfo & { file: string }) | null; error: string | null }>(() => ({ info: kept(), error: null }));
  const closeUnlisted = React.useRef(onUnlisted);
  closeUnlisted.current = onUnlisted;
  React.useEffect(() => {
    const held = attempt === 0 ? kept() : null;
    if (held) { setRead({ info: held, error: null }); return undefined; }
    let live = true;
    const at = settled;
    setRead(r => ({ info: r.info, error: null }));
    sendRef.current<ProjectInfo & { file: string }>('project', { id }).then(
      info => {
        cache.info = { id, settled: at, info };
        if (live) setRead({ info, error: null });
      },
      e => {
        if (!live) return;
        const reason = message(e);
        if (reason === 'That project is not in your list') closeUnlisted.current();
        else setRead({ info: null, error: reason });
      },
    );
    return () => { live = false; };
  }, [id, attempt, settled]);
  const { setInfo } = project;
  React.useEffect(() => {
    setInfo(read.info);
    return () => setInfo(null);
  }, [setInfo, read.info]);
  const back = <Button variant="ghost" size="sm" onClick={() => project.close()}><Icon name="moveLeft" />All projects</Button>;
  if (read.error) return (
    <Column gap="lg" pad="xl">
      <Cluster>{back}</Cluster>
      <Empty title="This project could not be read" description={read.error} action={<Button variant="outline" onClick={() => setAttempt(n => n + 1)}>Try again</Button>} />
    </Column>
  );
  if (!read.info) return (
    <Column gap="lg" pad="xl">
      <Cluster>{back}</Cluster>
      <Text as="p" variant="muted" role="status">Reading the project…</Text>
    </Column>
  );
  return <Workspace info={read.info} file={read.info.file} />;
}
