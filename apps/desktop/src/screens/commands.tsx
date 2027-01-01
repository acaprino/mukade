// The commands of the window that are Mukade's own, declared with Sigrid's `useCommand` from the table of src/keys.ts: the palette
// (Ctrl+K) lists them with the shell's, their keys run from anywhere in the window but a field, and the foot names the ones that work
// now. The views, the look and the search of the view are the shell's. A key that types belongs to a field, and an open dialog owns the
// keyboard: Sigrid keeps both (`useCommand`), and `when` keeps the rest.
import { useCommand } from '@acaprino/sigrid/assemblies';
import type { Controller } from '../controller.ts';
import { COMMANDS, type Place } from '../keys.ts';
import { launches } from '../quicklaunch.ts';
import { selectedRow, shownTab } from '../state.ts';

/** Escape, when no dialog, field or list answered it: leave the field, then Raw and Ask for the conversation, then the conversation for
 *  the overview and the list (where the two take turns, the list at once). */
function back(c: Controller): void {
  const active = document.activeElement;
  if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) { active.blur(); return; }
  const s = c.state;
  // An inspector that is a drawer closes with Escape from anywhere, as the shell's own does with the focus in it.
  if (!c.docked && s.view === 'chat' && c.chat.membersOpen === true) { c.chat.setMembersOpen(null); return; }
  if (!c.docked && s.view === 'harnesses' && c.finder.detailsOpen) { c.finder.setDetailsOpen(false); return; }
  if (s.view !== 'sessions') return;
  const tab = shownTab(s);
  if (tab === 'raw' || tab === 'ask') c.setTab('conversation');
  else if (c.singlePane) { if (s.sessionOpen) c.setSessionOpen(false); }
  else if (tab === 'conversation') { c.setTab('overview'); c.focusList(); }
}

function runners(c: Controller): Record<string, () => void> {
  const s = c.state;
  const chat = c.chat;
  return {
    'help-center': () => c.toggleHelp(),
    'search-everything': () => c.open({ kind: 'search' }),
    chat: () => c.chooseView(s.view === 'chat' ? 'sessions' : 'chat'),
    harnesses: () => c.chooseView(s.view === 'harnesses' ? 'sessions' : 'harnesses'),
    'quick-launch': () => c.open({ kind: 'quick-launch' }),
    ...Object.fromEntries(launches.map(spec => ['quick-launch-' + spec.id, () => c.open({ kind: 'quick-launch', harness: spec.id })])),
    'plugin-library': () => { c.setPluginSection('library'); c.chooseView('plugins'); },
    'plugin-workflows': () => { c.setPluginSection('workflows'); c.chooseView('plugins'); },
    'plugin-projects': () => { c.setPluginSection('projects'); c.chooseView('plugins'); },
    'plugin-activity': () => { c.setPluginSection('activity'); c.chooseView('plugins'); },
    settings: () => c.open({ kind: 'settings' }),
    scan: () => { void c.scanFolder(); },
    import: () => c.importDocument(),
    reload: () => c.reload(),
    hop: () => c.startHop(),
    export: () => { void c.exportSelected(false); },
    'export-as': () => { void c.exportSelected(true); },
    resume: () => { const row = selectedRow(s); if (row && s.installation !== null) void c.resume(s.installation, row.id); },
    'launch-here': () => c.open({ kind: 'quick-launch', cwd: selectedRow(s)?.cwd }),
    'start-in': () => c.startIn(),
    'open-reader': () => c.openSession(),
    details: () => c.toggleOverview(),
    turns: () => { void c.toggleTurns(); },
    'reader-down': () => c.readerKeys?.by(60),
    'reader-up': () => c.readerKeys?.by(-60),
    'reader-top': () => c.readerKeys?.top(),
    'reader-bottom': () => c.readerKeys?.end(),
    'chat-feed': () => chat.setView('feed'),
    'chat-swarm': () => chat.setView('swarm'),
    'chat-graph': () => chat.setView('graph'),
    'chat-next': () => chat.stepReplay(1),
    'chat-prev': () => chat.stepReplay(-1),
    'new-room': () => c.open({ kind: 'new-room' }),
    launch: () => c.open({ kind: 'launch' }),
    play: () => chat.togglePlay(),
    members: () => { if (chat.view === 'swarm') chat.setView('feed'); chat.setMembersOpen(!chat.membersOpen); },
    'start-service': () => { void chat.startService(); },
    'stop-service': () => chat.stopService(),
    back: () => back(c),
    keys: () => c.open({ kind: 'keys' }),
    'check-updates': () => { void c.finder.refresh(true); },
    'copy-details': () => c.finder.setDetailsOpen(!c.finder.detailsOpen),
  };
}

/** Declares them all. Called once by the window. */
export function useMukadeCommands(c: Controller): void {
  const s = c.state;
  const chat = c.chat;
  const places: Record<Place, boolean> = {
    always: true,
    session: s.view === 'sessions' && selectedRow(s) !== undefined,
    reader: s.view === 'sessions' && s.reader !== null && shownTab(s) === 'conversation',
    chat: s.view === 'chat',
    room: s.view === 'chat' && chat.running && chat.hasRoom,
    harnesses: s.view === 'harnesses',
  };
  const run = runners(c);
  // Some commands need more than a place: a service that runs, a session that can be read, a room that is open.
  const extra: Record<string, boolean> = {
    'new-room': chat.running,
    launch: chat.running && chat.current()?.closed_at === null,
    'start-service': chat.status?.state === 'stopped',
    'stop-service': chat.running,
    'chat-next': chat.running && chat.hasRoom,
    'chat-prev': chat.running && chat.hasRoom,
    'chat-feed': chat.running,
    'chat-graph': chat.running,
    'chat-swarm': chat.running,
    hop: !selectedRow(s)?.unreadable,
    export: !selectedRow(s)?.unreadable,
    'export-as': !selectedRow(s)?.unreadable,
    resume: !selectedRow(s)?.unreadable,
    'open-reader': !selectedRow(s)?.unreadable,
    'launch-here': Boolean(selectedRow(s)?.cwd),
    'start-in': Boolean(selectedRow(s) && selectedRow(s)!.unreadable && selectedRow(s)!.cwd),
    'check-updates': !c.finder.checkingUpdates,
  };
  for (const spec of COMMANDS) {
    // eslint-disable-next-line react-hooks/rules-of-hooks -- the table is a constant: the hooks are always called in the same order
    useCommand({
      id: spec.id,
      label: spec.title,
      group: spec.id.startsWith('quick-launch') ? 'Quick launch' : spec.id.startsWith('plugin-') ? 'Plugins' : spec.view === 'always' ? 'Mukade' : spec.view === 'session' || spec.view === 'reader' ? 'Session' : spec.view === 'harnesses' ? 'Harnesses' : 'Chat',
      keys: spec.keys,
      when: places[spec.view] && (extra[spec.id] ?? true) && c.dialog === null,
      run: run[spec.id] ?? (() => {}),
    });
  }
}
