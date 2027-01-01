// The window of Mukade: Sigrid's `AppWindow` with Mukade's four places, and in its regions what each place says. The controllers
// (src/controller.ts, chatcontroller.ts, harnesscontroller.ts) hold what the page remembers and ask Rust; this file puts them in the
// shell's regions and tells the window what the shell cannot know: the place in its title. The frame is the same in every place: a
// sidebar (installations and folders, rooms, sections), the content, and the foot with what the window last said. A place left comes
// back as it was (`Places`). What serves every place is a tool of the title bar: search everything, settings, help.
import { useEffect, useMemo, useRef, useState } from 'react';
import { AppWindow, ScreenBoundary, useNotify, useWindow, type AppView } from '@acaprino/sigrid/shell';
import { Note } from '@acaprino/sigrid/components';
import { Button, Column, Icon } from '@acaprino/sigrid/primitives';
import { Places, ToolbarButton } from '@acaprino/sigrid/layout';
import { Controller } from '../controller.ts';
import { FOOTER } from '../keys.ts';
import { shownTab, type ViewId } from '../state.ts';
import { useMukadeCommands } from './commands.tsx';
import { ChatScreen } from './chat.tsx';
import { Dialogs } from './dialogs.tsx';
import { HarnessesScreen } from './harnesses.tsx';
import Help from './help.tsx';
import { InstallationInspector } from './installation.tsx';
import { ControllerContext, useController, useStore } from './hooks.ts';
import { MembersInspector } from './members.tsx';
import { HarnessesSidebar, PluginsSidebar, RoomsSidebar, SessionsSidebar } from './sidebar.tsx';
import { SessionsScreen } from './sessions.tsx';
import { StatusLine } from './status.tsx';

import { RegistryProvider, useRegistry } from '../plugins/registry.tsx';
import { SyncProvider } from '../plugins/useSync.tsx';
import type { SyncEntry } from '../plugins/Sync.tsx';
import { PluginsScreen } from '../plugins/PluginsScreen.tsx';
import { ProjectProvider, useProject } from '../plugins/state/useProject.tsx';
import { ProjectJobsProvider, useJobs } from '../plugins/pages/project/write/useJobs.tsx';
import { ProjectActions, ProjectInspector } from '../plugins/pages/project/Workspace.tsx';
import { indexProjectPlugins } from '../plugins/pages/project/write/jobs.ts';

const VIEWS: AppView<ViewId>[] = [
  { id: 'sessions', label: 'Sessions', icon: 'history', command: 'Go to Sessions' },
  { id: 'chat', label: 'Chat', icon: 'threads', command: 'Go to Chat' },
  { id: 'harnesses', label: 'Harnesses', icon: 'terminal', command: 'Go to Harnesses' },
  { id: 'plugins', label: 'Plugins', icon: 'package', command: 'Go to Plugins' },
];

/** The tools that serve every place, at the end of the title bar. */
function Tools({ c }: { c: Controller }) {
  return (
    <>
      <ToolbarButton label="Quick launch" shortcut="Ctrl Shift N" icon={<Icon name="terminal" />} onClick={() => c.open({ kind: 'quick-launch' })} />
      <ToolbarButton label="Search everything" shortcut="Ctrl Shift F" icon={<Icon name="compass" />} onClick={() => c.open({ kind: 'search' })} />
      <ToolbarButton label="Settings" shortcut="Ctrl ," icon={<Icon name="sliders" />} onClick={() => c.open({ kind: 'settings' })} />
      <ToolbarButton label="Help" shortcut="F1" icon={<Icon name="help" />} pressed={c.state.view === 'help'} onClick={() => c.toggleHelp()} />
    </>
  );
}

function Window() {
  const c = useController();
  const project = useProject();
  const { snapshot } = useRegistry();
  const { active } = useJobs();
  const [entry, setEntry] = useState<SyncEntry>();
  function installProject() {
    const { info, view } = project;
    if (!info?.file || !view || !snapshot) return;
    const plugin = indexProjectPlugins(snapshot.registry.plugins)({ id: view.id, path: info.file });
    setEntry(plugin ? { pluginId: plugin.id } : { source: info.file, name: info.project.name || info.plugin.name });
    c.setPluginSection('library');
  }
  const chat = c.chat;
  useStore(chat);
  useStore(c.harnesses);
  useStore(c.finder);
  const notify = useNotify();
  const window_ = useWindow();
  // One for each place: a place left stays in the page, out of sight.
  const sessionsField = useRef<HTMLInputElement>(null);
  const pluginsField = useRef<HTMLInputElement>(null);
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
  const viewLabel = view === 'help' ? 'Help' : VIEWS.find(one => one.id === view)!.label;
  useEffect(() => { window_.setTitle(`${viewLabel} - Mukade`); }, [window_, viewLabel]);

  const reading = view === 'sessions' && s.reader?.transcript && shownTab(s) === 'conversation';
  const showProject = view === 'plugins' && s.pluginSection === 'projects';
  const leaveProject = useRef(project.leave);
  leaveProject.current = project.leave;
  const wasProject = useRef(false);
  useEffect(() => {
    if (wasProject.current && !showProject) leaveProject.current();
    wasProject.current = showProject;
  }, [showProject]);
  const search: Record<ViewId, (() => void) | undefined> = {
    // The turns of the conversation, when it is on screen and the person is not in the list; else the list, brought back where the session has its place.
    sessions: () => {
      if (reading && (c.singlePane ? s.sessionOpen : !document.activeElement?.closest('[role=tree]'))) { c.focusReaderSearch(); return; }
      if (!c.singlePane || !s.sessionOpen) { sessionsField.current?.focus(); return; }
      s.sessionOpen = false;
      c.touch();
      setTimeout(() => sessionsField.current?.focus());
    },
    chat: () => c.focusChatFilter(),
    harnesses: () => c.focusHarnessFilter(),
    plugins: s.pluginSection === 'library' ? () => pluginsField.current?.focus() : undefined,
    help: () => c.focusHelp(),
  };
  // Without the command line nothing can be read or written: the place gives its content to why, said once, with Retry. The Harnesses
  // page says it itself, above the copies the finder (a program of its own) still lists.
  const blocked = s.commandLine !== null && view !== 'harnesses' && view !== 'help';

  return (
    <AppWindow
      views={VIEWS}
      view={view}
      contentLabel={viewLabel}
      onView={(next) => c.chooseView(next)}
      search={search[view]}
      tools={<Tools c={c} />}
      footer={<StatusLine state={s} phase={active[0]?.phase} />}
      sidebar={view === 'sessions' ? (state) => <SessionsSidebar state={state} />
        : view === 'chat' ? (state) => <RoomsSidebar state={state} />
          : view === 'harnesses' ? (state) => <HarnessesSidebar state={state} />
            : view === 'plugins' ? (state) => <PluginsSidebar state={state} /> : undefined}
      inspector={blocked ? undefined
        : view === 'chat' && chat.running && chat.view !== 'swarm' ? <ScreenBoundary of={chat.room}><MembersInspector /></ScreenBoundary>
          : showProject ? <ScreenBoundary><ProjectInspector /></ScreenBoundary>
            : view === 'harnesses' ? <ScreenBoundary of={c.finder.selected}><InstallationInspector /></ScreenBoundary> : undefined}
      actions={!blocked && showProject && project.view && project.info
        ? <ProjectActions onInstall={installProject} checkingProject={!snapshot} /> : undefined}
      hints={FOOTER[reading ? 'reader' : view]}
    >
      {blocked ? (
        <Column gap="lg" pad="lg">
          <Note
            tone="error"
            title="Mukade's command line is not available"
            actions={<Button variant="outline" onAction={() => c.retryCommandLine()}><Icon name="refresh" />Retry</Button>}
          >
            {s.commandLine}
          </Note>
        </Column>
      ) : (
        <Places<ViewId>
          current={view}
          prepare={['sessions', 'chat', 'harnesses', 'plugins']}
          screens={{
            sessions: <SessionsScreen field={sessionsField} />,
            chat: <ChatScreen />,
            harnesses: <HarnessesScreen />,
            plugins: (
              <PluginsScreen section={s.pluginSection} field={pluginsField} entry={entry} onEntered={() => setEntry(undefined)}
                onAiSettings={() => c.open({ kind: 'settings' })} />
            ),
            help: <Help />,
          }}
        />
      )}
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
