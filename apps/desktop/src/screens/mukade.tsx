// The window of Mukade: Sigrid's `AppWindow` with Mukade's views, and in its regions what each view says. The controllers
// (src/controller.ts, chatcontroller.ts, harnesscontroller.ts) hold what the page remembers and ask Rust; this file puts them in the
// shell's regions and tells the window what the shell cannot know: the view in its title. Sessions has the installations and the
// folders in its sidebar and the details of the session in its inspector; Chat the rooms and the members, and only while the service
// runs; Harnesses is a page of cards with the details of the chosen copy in its inspector. Settings are a dialog of the palette, not a view.
import { useEffect, useMemo, useRef, useState } from 'react';
import { AppWindow, ScreenBoundary, useNotify, useWindow, type AppView } from '@acaprino/sigrid/shell';
import { useMedia } from '@acaprino/sigrid';
import { Note } from '@acaprino/sigrid/components';
import { Button, Cluster, Column, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Icon } from '@acaprino/sigrid/primitives';
import { APP_SHELL_STEPS, useAppShell } from '@acaprino/sigrid/layout';
import { Controller } from '../controller.ts';
import { FOOTER } from '../keys.ts';
import type { ViewId } from '../state.ts';
import { useMukadeCommands } from './commands.tsx';
import { RoomStatus } from './chatviews.tsx';
import { ChatScreen } from './chat.tsx';
import { Dialogs } from './dialogs.tsx';
import { SessionInspector } from './detail.tsx';
import { HarnessesScreen } from './harnesses.tsx';
import Help from './help.tsx';
import { InstallationInspector } from './installation.tsx';
import { ControllerContext, useController, useStore } from './hooks.ts';
import { MembersInspector } from './members.tsx';
import { RoomsSidebar, SessionsSidebar } from './sidebar.tsx';
import { SessionsScreen } from './sessions.tsx';
import { Status } from './status.tsx';

import { RegistryProvider } from '../plugins/registry.tsx';
import { SyncProvider } from '../plugins/useSync.tsx';
import { PluginsScreen, PluginStatus, SyncActions } from '../plugins/Sync.tsx';

import { ProjectProvider, useProject } from '../plugins/state/useProject.tsx';
import { ProjectJobsProvider, useJobs } from '../plugins/pages/project/write/useJobs.tsx';
import { Projects } from '../plugins/pages/Projects.tsx';
import { ProjectActions, ProjectInspector } from '../plugins/pages/project/Workspace.tsx';
import { indexProjectPlugins } from '../plugins/pages/project/write/jobs.ts';
import { useRegistry } from '../plugins/registry.tsx';
import type { SyncEntry } from '../plugins/Sync.tsx';

const VIEWS: AppView<ViewId>[] = [
  { id: 'sessions', label: 'Sessions', icon: 'history', command: 'Go to Sessions' },
  { id: 'chat', label: 'Chat', icon: 'threads', command: 'Go to Chat' },
  { id: 'harnesses', label: 'Harnesses', icon: 'package', command: 'Go to Harnesses' },
  { id: 'projects', label: 'Plugin Synthesis', icon: 'structure', command: 'Go to Plugin Synthesis' },
  { id: 'plugins', label: 'Plugins', icon: 'refresh', command: 'Go to Plugins' },
  { id: 'help', label: 'Help', icon: 'help', command: 'Open documentation and CLI reference' },
];
// In Sigrid's stacked tabs, “Plugin…” would be hard to distinguish from the adjacent “Plugins”.
const STACKED_VIEWS = VIEWS.map(view => view.id === 'projects' ? { ...view, label: 'Synthesis' } : view);

/** The four actions of every view. On a narrow frame they fold into one menu, so that the view keeps its height. */
function Actions({ c }: { c: Controller }) {
  const actions = [
    { icon: 'folder', label: 'Scan folder', title: 'Look for portable or custom installations in a folder', run: () => void c.scanFolder() },
    { icon: 'upload', label: 'Import', title: 'Write a dump document into an installation', run: () => c.importDocument() },
    { icon: 'refresh', label: 'Reload', title: 'Read every store again', run: () => void c.reload() },
    { icon: 'search', label: 'Search everything', title: 'Search guides, rooms, members, messages and sessions', run: () => c.open({ kind: 'search' }) },
  ] as const;
  if (useAppShell().sidebar === 'drawer') {
    return (
      <Cluster justify="end">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline"><Icon name="more" />Actions</Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {actions.map((one) => <DropdownMenuItem key={one.label} onSelect={one.run}><Icon name={one.icon} />{one.label}</DropdownMenuItem>)}
          </DropdownMenuContent>
        </DropdownMenu>
      </Cluster>
    );
  }
  return (
    <Cluster gap="sm" justify="end">
      {actions.map((one) => <Button key={one.label} variant="outline" onClick={one.run} title={one.title}><Icon name={one.icon} />{one.label}</Button>)}
    </Cluster>
  );
}

function Window() {
  const c = useController();
  const project = useProject();
  const { snapshot, error, reload } = useRegistry();
  const { active } = useJobs();
  const [entry, setEntry] = useState<SyncEntry>();
  function installProject() {
    const { info, view } = project;
    if (!info?.file || !view || !snapshot) return;
    const plugin = indexProjectPlugins(snapshot.registry.plugins)({ id: view.id, path: info.file });
    setEntry(plugin ? { pluginId: plugin.id } : { source: info.file, name: info.project.name || info.plugin.name });
    c.chooseView('plugins');
  }
  const chat = c.chat;
  useStore(chat);
  useStore(c.harnesses);
  useStore(c.finder);
  const notify = useNotify();
  const window_ = useWindow();
  const field = useRef<HTMLInputElement>(null);
  const s = c.state;
  c.notice = (text, say) => notify(text, {
    ...(say?.error ? { kind: 'error' as const } : {}),
    ...(say?.undo ? { undo: { onClick: () => { void say.undo!(); } } } : {}),
  });
  useMukadeCommands(c);
  useEffect(() => { void c.start(); }, [c]);

  // The chat is read while it is shown, and not otherwise.
  const view = s.view;
  useEffect(() => {
    if (view === 'chat') chat.show(); else chat.hide();
    return () => chat.hide();
  }, [chat, view]);
  // Keep the full name for Alt+Tab and screen readers even when the visible tab is shortened.
  const stacked = useMedia(`(width < ${APP_SHELL_STEPS.rail}px)`);
  const viewLabel = VIEWS.find(one => one.id === view)!.label;
  useEffect(() => { window_.setTitle(`${viewLabel} - Mukade`); }, [window_, viewLabel]);

  const chatOn = view === 'chat' && chat.running;
  const help = view === 'help';
  const asking = view === 'sessions' && s.reader?.tab === 'ask';
  const showRoom = chatOn && !!chat.current();
  const swarm = showRoom && chat.view === 'swarm';
  let screen;
  if (view === 'sessions') screen = <SessionsScreen field={field} />;
  else if (help) screen = <Help />;
  else if (view === 'chat') screen = <ChatScreen />;
  else if (view === 'projects') screen = error
    ? <Note tone="error" title="Could not read plugin projects" actions={<Button onAction={reload}>Retry</Button>}>{error}</Note>
    : <Projects />;
  else if (view === 'plugins') screen = <PluginsScreen field={field} entry={entry} onEntered={() => setEntry(undefined)} />;
  else screen = <HarnessesScreen />;
  const place = view === 'sessions' && s.reader ? 'reader' : view;
  // Without the command line nothing can be read or written: the view gives its place to why, said once, with Retry. The Harnesses
  // page says it itself, above the copies the finder (a program of its own) still lists.
  const blocked = s.commandLine !== null && view !== 'harnesses' && !help;
  if (blocked) {
    screen = (
      <Column gap="lg" pad="lg">
        <Note
          tone="error"
          title="Mukade's command line is not available"
          actions={<Button variant="outline" onAction={() => c.retryCommandLine()}><Icon name="refresh" />Retry</Button>}
        >
          {s.commandLine}
        </Note>
      </Column>
    );
  }

  return (
    <AppWindow
      views={stacked ? STACKED_VIEWS : VIEWS}
      view={view}
      contentLabel={viewLabel}
      onView={(next) => c.chooseView(next)}
      search={view === 'sessions' && s.reader?.tab === 'conversation' && s.reader.transcript
        ? () => c.focusReaderSearch()
        : view === 'sessions' || view === 'plugins'
        ? () => field.current?.focus()
        : view === 'chat'
          ? () => c.focusChatFilter()
          : view === 'harnesses' ? () => c.focusHarnessFilter() : help ? () => c.focusHelp() : undefined}
      status={help || ((asking || view === 'harnesses') && !s.job && !s.statusError) ? undefined : showRoom && !blocked && !s.job ? <RoomStatus chat={chat} compact={stacked} /> : view === 'projects' ? active[0]?.phase ?? 'Plugin projects' : view === 'plugins' ? <PluginStatus /> : <Status state={s} />}
      sidebar={blocked ? undefined : view === 'sessions' ? (state) => <SessionsSidebar state={state} /> : chatOn && !swarm ? (state) => <RoomsSidebar state={state} /> : undefined}
      inspector={blocked ? undefined : view === 'sessions'
        ? <ScreenBoundary of={s.selected}><SessionInspector /></ScreenBoundary>
        : chatOn && !swarm ? <ScreenBoundary of={chat.room}><MembersInspector /></ScreenBoundary>
          : view === 'projects' ? <ScreenBoundary><ProjectInspector /></ScreenBoundary>
          : view === 'harnesses' ? <ScreenBoundary of={c.finder.selected}><InstallationInspector /></ScreenBoundary> : undefined}
      actions={view === 'chat' || view === 'harnesses' || asking || help ? undefined : view === 'projects' ? (project.view && project.info
        ? <ProjectActions onInstall={installProject} checkingProject={!snapshot} />
        : <Button variant="outline" onClick={() => c.open({ kind: 'settings' })}>AI settings</Button>) : view === 'plugins' ? <SyncActions /> : <Actions c={c} />}
      hints={FOOTER[place]}
    >
      {screen}
      <Dialogs c={c} />
    </AppWindow>
  );
}

export function Mukade() {
  const controller = useMemo(() => new Controller(), []);
  return (
    <ControllerContext value={controller}>
      <RegistryProvider><SyncProvider><ProjectJobsProvider><ProjectProvider><Window /></ProjectProvider></ProjectJobsProvider></SyncProvider></RegistryProvider>
    </ControllerContext>
  );
}
