// The sidebar of each place, in Sigrid's `Sidebar` that the shell gives its state: every place has one, so the frame never moves.
// Sessions: the installations (the standard stores, then the scanned ones) and the folders of the one chosen. Chat: the rooms, with a
// filter. Harnesses and Plugins: their sections.
import { useMemo, useState } from 'react';
import { SearchField } from '@acaprino/sigrid/components';
import type { SidebarState } from '@acaprino/sigrid/shell';
import { Badge, Button, Count, Icon, Text, type IconName } from '@acaprino/sigrid/primitives';
import { NavItem, Sidebar, SidebarGroup, SidebarRow, useAppShell } from '@acaprino/sigrid/layout';
import { roomDocument } from '../search/client.ts';
import { useRanked } from '../search/useRanked.ts';
import { needsAttention } from '../finder.ts';
import { currentInstallation, type HarnessSection, type PluginSection } from '../state.ts';
import { folders, plural } from '../tree.ts';
import { shortTime } from '../time.ts';
import type { Installation } from '../types.ts';
import { syncHeadline } from '../plugins/model.ts';
import { useRegistry } from '../plugins/registry.tsx';
import { useSync } from '../plugins/useSync.tsx';
import { HarnessMark } from './mark.tsx';
import { useController, useStore } from './hooks.ts';

/** What a count in the sidebar counts, read after its number, in the singular for one. */
const SESSIONS = (n: number | string) => (n === 1 ? 'session' : 'sessions');
const INSTALLATIONS = (n: number | string) => (n === 1 ? 'installation' : 'installations');
const COPIES = (n: number | string) => (n === 1 ? 'copy to look at' : 'copies to look at');
const CHANGES = (n: number | string) => (n === 1 ? 'change to apply' : 'changes to apply');
const ROOMS = (n: number | string) => (n === 1 ? 'room' : 'rooms');

export function folderKey(cwd: string | null): string {
  return cwd === null ? '*all' : cwd === '' ? '*unknown' : cwd;
}

function InstallationItem({ item, current, onPick }: { item: Installation; current: boolean; onPick: () => void }) {
  return (
    <NavItem
      icon={<HarnessMark harness={item.harness} />}
      current={current}
      title={item.error ? `${item.label}: ${item.error}` : item.store}
      end={item.error ? <Badge tone="danger">error</Badge> : <Count value={item.count} label={SESSIONS} />}
      description={item.scanned ? 'Found by scan' : undefined}
      onClick={onPick}
    >{item.label}</NavItem>
  );
}

export function SessionsSidebar({ state }: { state: SidebarState }) {
  const c = useController();
  const s = c.state;
  const current = currentInstallation(s);
  const list = useMemo(() => folders(s.rows), [s.rows]);
  const selectedFolder = s.folder;
  const folderItems = useMemo(() => list.map((folder) => (
    <NavItem
      key={folderKey(folder.cwd)}
      icon={<Icon name="folder" />}
      current={folder.cwd === selectedFolder}
      title={folder.cwd || undefined}
      end={<Count value={folder.count} label={SESSIONS} />}
      onClick={() => c.pickFolder(folder.cwd)}
    >{folder.label}</NavItem>
  )), [c, list, selectedFolder]);
  const standard = s.installations.filter((item) => !item.scanned);
  const scanned = s.installations.filter((item) => item.scanned);
  return (
    <Sidebar aria-label="Installations and folders" header={<SidebarRow>Installations <Count value={s.installations.length} label={INSTALLATIONS} /></SidebarRow>} {...state}>
      <SidebarGroup>
        {standard.map((item) => <InstallationItem key={item.key} item={item} current={item.key === s.installation} onPick={() => void c.pickInstallation(item.key)} />)}
      </SidebarGroup>
      {scanned.length ? (
        <SidebarGroup label="Found by scan" icon={<Icon name="search" />}>
          {scanned.map((item) => <InstallationItem key={item.key} item={item} current={item.key === s.installation} onPick={() => void c.pickInstallation(item.key)} />)}
        </SidebarGroup>
      ) : null}
      <SidebarGroup label={current ? `Folders of ${current.label}` : 'Folders'} icon={<Icon name="folder" />}>
        {folderItems}
      </SidebarGroup>
    </Sidebar>
  );
}

export function RoomsSidebar({ state }: { state: SidebarState }) {
  const c = useController();
  const chat = c.chat;
  useStore(chat);
  const layout = useAppShell();
  const rail = layout.sidebar === 'rail' || (layout.sidebar !== 'drawer' && state.collapsed);
  const [query, setQuery] = useState('');
  const text = rail ? '' : query.trim();
  const documents = useMemo(() => chat.rooms.map(roomDocument), [chat.rooms]);
  const ranked = useRanked(documents, text);
  const rooms = !text ? chat.rooms : ranked ? ranked.hits.map(i => chat.rooms[i])
    : chat.rooms.filter(room => room.name.toLowerCase().includes(text.toLowerCase()));
  return (
    <Sidebar
      aria-label="Rooms"
      header={(
        <SidebarRow
          end={<Button variant="ghost" size="icon-sm" aria-label="New room" title="New room (N)" disabled={!chat.running} onClick={() => c.open({ kind: 'new-room' })}><Icon name="plus" /></Button>}
        >Rooms <Count value={chat.rooms.length} label={ROOMS} /></SidebarRow>
      )}
      {...state}
    >
      {rail || !chat.running ? null : <SearchField variant="inset" value={query} onValueChange={setQuery}
        aria-label="Filter the rooms" placeholder="Search rooms" title="Search by topic, name or ID" />}
      {text && !rooms.length ? <Text variant="muted" role="status">
        {documents.length && (!ranked || ranked.mode === 'loading') ? 'Searching rooms…' : 'No rooms found'}
      </Text> : null}
      <SidebarGroup>
        {rooms.map((room) => (
          <NavItem
            key={room.room_id}
            icon={<Icon name="threads" />}
            current={room.room_id === chat.room}
            description={`${plural(room.members, 'member', 'members')} · ${plural(room.events, 'event', 'events')} · ${shortTime(room.last_activity ?? room.opened_at)}`}
            end={room.closed_at ? <Badge variant="secondary">closed</Badge> : chat.mine[room.room_id] ? <Badge tone="info">joined</Badge> : undefined}
            onClick={() => chat.pickRoom(room.room_id)}
          >{room.name}</NavItem>
        ))}
      </SidebarGroup>
    </Sidebar>
  );
}

export const HARNESS_SECTIONS: readonly { id: HarnessSection; label: string; icon: IconName }[] = [
  { id: 'all', label: 'All copies', icon: 'layers' },
  { id: 'attention', label: 'Needs attention', icon: 'alert' },
  { id: 'portable', label: 'Portable', icon: 'folder' },
  { id: 'overview', label: 'By harness', icon: 'terminal' },
];

export function HarnessesSidebar({ state }: { state: SidebarState }) {
  const c = useController();
  useStore(c.finder);
  const attention = c.finder.records.filter(needsAttention).length;
  return (
    <Sidebar aria-label="Sections of Harnesses" header={<SidebarRow>Harnesses</SidebarRow>} {...state}>
      <SidebarGroup>
        {HARNESS_SECTIONS.map(({ id, label, icon }) => (
          <NavItem key={id} icon={<Icon name={icon} />} current={c.state.harnessSection === id}
            end={id === 'attention' && attention ? <Count value={attention} label={COPIES} /> : undefined}
            onClick={() => c.setHarnessSection(id)}>{label}</NavItem>
        ))}
      </SidebarGroup>
    </Sidebar>
  );
}

export const PLUGIN_SECTIONS: readonly { id: PluginSection; label: string; icon: IconName }[] = [
  { id: 'library', label: 'Library', icon: 'library' },
  { id: 'workflows', label: 'Workflows', icon: 'listOrdered' },
  { id: 'projects', label: 'Projects', icon: 'hammer' },
  { id: 'activity', label: 'Activity', icon: 'history' },
];

export function PluginsSidebar({ state }: { state: SidebarState }) {
  const c = useController();
  const { snapshot } = useRegistry();
  const { plan } = useSync();
  const changes = snapshot ? syncHeadline(snapshot, plan).operations : 0;
  return (
    <Sidebar aria-label="Sections of Plugins" header={<SidebarRow>Plugins</SidebarRow>} {...state}>
      <SidebarGroup>
        {PLUGIN_SECTIONS.map(({ id, label, icon }) => (
          <NavItem key={id} icon={<Icon name={icon} />} current={c.state.pluginSection === id}
            end={id === 'library' && changes ? <Count value={changes} label={CHANGES} /> : undefined}
            onClick={() => c.setPluginSection(id)}>{label}</NavItem>
        ))}
      </SidebarGroup>
    </Sidebar>
  );
}
