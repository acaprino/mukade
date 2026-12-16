// The chat view (spec 2026-11-16, layer A): the room in two views of the same events, the feed and beside it the graph, in a `SplitPane`
// (where only one fits, the one chosen in a `ToggleGroup`); an event chosen in either is the one the other shows. One
// filter, the replay of the room as a slider, and under it a composer through which the window writes as the room's host. The rooms are
// the sidebar's and the members the inspector's (members.tsx). Without the service running the view says so, with the button that
// starts it.
import { Disclosure, Empty, Note, SearchField } from '@acaprino/sigrid/components';
import { Panel, SplitPane, useAppShell } from '@acaprino/sigrid/layout';
import { PromptInput } from '@acaprino/sigrid/assemblies';
import { Badge, Button, Cell, Cluster, Column, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger, Icon, Input, Slider, Spacer, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { FormField } from '@acaprino/sigrid/components';
import { useEffect, useId, useRef, useState } from 'react';
import { GROUPS, activeMentions, memberNameRefusal, type Group } from '../chatmodel.ts';
import { CHAT_VIEWS, type ChatController, type ChatViewId } from '../chatcontroller.ts';
import type { Controller } from '../controller.ts';
import { plural } from '../tree.ts';
import type { Room } from '../types.ts';
import { Feed, Graph } from './chatviews.tsx';
import { useController, useStore } from './hooks.ts';
import { HarnessMark } from './mark.tsx';

const KIND_LABEL: Record<Group, string> = { message: 'Messages', signal: 'Signals', system: 'System' };
const VIEW_LABEL: Record<ChatViewId, string> = { feed: 'Feed', graph: 'Graph' };

/** The service is off or does not answer: what it says, and the button that starts it. */
function Off({ chat }: { chat: ChatController }) {
  const status = chat.status;
  const stopped = status?.state === 'stopped';
  return (
    <Empty
      fill
      title={status ? (stopped ? 'The chat service is not running' : 'The chat service does not answer') : 'Looking for the chat service…'}
      description={(
        <Column gap="sm" align="center">
          {status ? <Text as="p">Start it here, or in a terminal with <Text mono>mukade chat start</Text>.</Text> : null}
          {status?.message ? <Note tone="info" title={status.message} /> : null}
          {chat.error ? <Note tone="error" title={chat.error} /> : null}
          {stopped && chat.portTaken ? (
            <Note
              tone="warning"
              title="Another program uses the chat service’s port"
              actions={<Button variant="outline" disabled={chat.busy !== null} onClick={() => void chat.startService(true)}>Start on a new port</Button>}
            >
              Stop that program and start again, or start the service on a new port. A harness connected with mukade chat connect then needs connecting again.
            </Note>
          ) : null}
        </Column>
      )}
      action={stopped ? <Button variant="default" loading={chat.busy !== null} loadingText="Starting…" onClick={() => void chat.startService()}><Icon name="play" />Start the service</Button> : undefined}
    />
  );
}

/** A service started before an update keeps running, at its own version: it says so, with the way to stop it. */
function OtherVersion({ chat }: { chat: ChatController }) {
  const message = chat.status?.message;
  if (!message) return null;
  return (
    <Note
      tone="warning"
      title="The chat service is another version"
      actions={<Button variant="outline" size="sm" disabled={chat.busy !== null} onClick={() => chat.stopService()}>Stop the service…</Button>}
    >
      {message}
    </Note>
  );
}

/** The kinds of event and the members the filter keeps, and the text it asks the service for. */
function Filters({ chat, focusNow = false }: { chat: ChatController; focusNow?: boolean }) {
  const c = useController();
  const field = useRef<HTMLInputElement>(null);
  // Ctrl+F in the chat comes here: the shell's search of the view.
  useEffect(() => {
    c.focusChatFilter = () => field.current?.focus();
    if (focusNow) field.current?.focus();
    return () => { c.focusChatFilter = () => {}; };
  }, [c, focusNow]);
  return (
    <Column gap="sm">
      <SearchField ref={field} aria-label="Filter the messages by text" placeholder="Filter messages" value={chat.textInput} onValueChange={(value) => chat.setText(value)} />
      <Cluster gap="sm">
        <Cluster role="group" aria-label="Kinds of events" gap="xs">
          {GROUPS.map((kind) => <Button key={kind} variant="outline" size="sm" aria-pressed={chat.kinds.includes(kind)} onClick={() => chat.toggleKind(kind)}>{KIND_LABEL[kind]}</Button>)}
        </Cluster>
        {chat.members.length > 1 ? (
          <Cluster role="group" aria-label="Only these members" gap="xs">
            {chat.members.map((member) => (
              <Button key={member.member_id} variant="outline" size="sm" aria-pressed={chat.only.includes(member.member_id)} onClick={() => chat.toggleOnly(member.member_id)}>
                <HarnessMark harness={member.harness} />{member.name}
              </Button>
            ))}
          </Cluster>
        ) : null}
        {chat.filtered ? <Button variant="ghost" size="sm" onClick={() => chat.clearFilter()}>Clear</Button> : null}
      </Cluster>
    </Column>
  );
}

/** The replay of the room: play from the selection, step, and a slider over the events the filter shows. */
function Replay({ chat }: { chat: ChatController }) {
  const shown = chat.shown();
  const selected = chat.selected();
  const at = Math.max(0, selected ? shown.indexOf(selected) : shown.length - 1);
  return (
    <Cluster gap="sm" role="group" aria-label="Replay the room" wrap={false}>
      <Button variant="outline" size="icon-sm" aria-label={chat.playing ? 'Pause' : 'Play from here'} title={chat.playing ? 'Pause' : 'Play from here'} onClick={() => chat.togglePlay()}><Icon name={chat.playing ? 'pause' : 'play'} /></Button>
      <Button variant="ghost" size="icon-sm" aria-label="Previous event" disabled={at <= 0} onClick={() => { chat.choose(shown[at - 1]!.event_id); }}><Icon name="moveLeft" /></Button>
      <Button variant="ghost" size="icon-sm" aria-label="Next event" disabled={at >= shown.length - 1} onClick={() => { chat.choose(shown[at + 1]!.event_id); }}><Icon name="moveRight" /></Button>
      <Cell grow>
        <Slider aria-label="Replay position" min={0} max={Math.max(0, shown.length - 1)} step={1} value={at} disabled={shown.length < 2} onValueChange={(value) => { const event = shown[value]; if (event) chat.choose(event.event_id); }} />
      </Cell>
      <Text variant="muted">{shown.length ? `${at + 1} / ${shown.length}` : '0 / 0'}</Text>
    </Cluster>
  );
}

/** What the window may write: to everyone or to the members picked, as the room's host. */
function Composer({ chat, room }: { chat: ChatController; room: Room }) {
  const submitted = useRef(false);
  const feedback = useId();
  const mine = chat.mine[room.room_id]!;
  const draft = chat.draft();
  const others = chat.members.filter((member) => member.left_at === null && member.member_id !== mine.member_id);
  const to = draft.to.filter((name) => others.some((member) => member.name === name));
  const marks = activeMentions(draft.text, chat.members);
  const mentions = marks.map(({ name }) => name);
  const everyone = mentions.includes('all');
  const named = [...new Set([...to, ...mentions])];
  const workers = others.filter((member) => member.role === 'worker' && (everyone || named.includes(member.name))).map((member) => member.name);
  const stale = chat.writeError?.startsWith('stale_member');
  const sending = chat.busy === 'sending';
  return (
    <Column gap="sm">
      <PromptInput
        label="Message"
        describedBy={feedback}
        placeholder="Write to the room. @name addresses a member."
        value={draft.text}
        marks={marks}
        sendLabel={mine.role === 'lead' && workers.length ? 'Send instruction' : undefined}
        onValueChange={(value) => {
          // PromptInput asks for an empty value after submit. The controller clears it on acknowledgement.
          if (!submitted.current) chat.setDraft(value);
          submitted.current = false;
        }}
        onSubmit={(text) => {
          submitted.current = true;
          void chat.send(text);
        }}
        readOnly={sending}
        tools={(
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="sm" disabled={sending} title="Who the message goes to"><Icon name="contacts" />To: {to.length ? to.join(', ') : 'from the message'}</Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start">
              <DropdownMenuCheckboxItem checked={to.length === 0} closeOnSelect={false} onCheckedChange={() => chat.setRecipients([])}>From the message (@name)</DropdownMenuCheckboxItem>
              <DropdownMenuSeparator />
              {others.map((member) => (
                <DropdownMenuCheckboxItem
                  key={member.member_id}
                  checked={to.includes(member.name)}
                  closeOnSelect={false}
                  onCheckedChange={(on) => chat.setRecipients(on ? [...to, member.name] : to.filter((name) => name !== member.name))}
                >
                  {member.name}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      />
      <Cluster gap="sm">
        {sending ? <Text id={feedback} variant="muted" role="status">Sending message…</Text> : chat.writeText
          ? <Text id={feedback} tone="danger" role="alert">{stale ? `The window’s handle in ${room.name} no longer writes.` : chat.writeText}</Text>
          : mine.role === 'lead' && workers.length
            ? <Text id={feedback} tone="warning">An instruction to {workers.join(', ')}: {workers.length === 1 ? 'it answers' : 'each answers'} with done or blocked.</Text>
            : <Text id={feedback} variant="muted">to {everyone || !named.length ? 'everyone' : named.join(', ')}</Text>}
        {stale ? <Button variant="outline" size="sm" onClick={() => void chat.rejoin(room)}>Rejoin</Button> : null}
        <Spacer />
        <Text variant="muted">as {mine.name} · {mine.role}</Text>
        <Button variant="ghost" size="sm" disabled={chat.busy !== null} title="The window leaves the room" onClick={() => void chat.leave(room)}>Leave the room</Button>
      </Cluster>
    </Column>
  );
}

/** To write here the window joins the room as a member of its own, under a name and as a peer or a lead. */
function Join({ chat, room }: { chat: ChatController; room: Room }) {
  const refusal = chat.joinName ? memberNameRefusal(chat.joinName, chat.members) : null;
  return (
    <form onSubmit={(event) => { event.preventDefault(); void chat.join(room); }}>
      <Column gap="sm">
        <Text variant="muted">To write here, the window joins the room as a member of its own; what it sends reaches the agents as yours.</Text>
        <Cluster gap="md" align="end">
          <FormField label="Name" error={chat.writeText && !chat.mine[room.room_id] ? chat.writeText : refusal ?? undefined}>
            <Input value={chat.joinName} autoComplete="off" spellCheck={false} onChange={(event) => chat.setJoin(event.target.value)} />
          </FormField>
          <ToggleGroup aria-label="Role" value={chat.joinRole} onValueChange={(role) => chat.setJoin(chat.joinName, role as 'peer' | 'lead')}>
            <ToggleGroupItem value="peer">peer</ToggleGroupItem>
            <ToggleGroupItem value="lead">lead</ToggleGroupItem>
          </ToggleGroup>
          <Button type="submit" variant="default" loading={chat.busy === 'joining'} loadingText="Joining…">Join</Button>
        </Cluster>
        <Text variant="muted">{chat.joinRole === 'lead' ? 'A lead’s message to a worker is an instruction the worker answers.' : 'A peer reads and writes to everyone or to chosen members.'}</Text>
      </Column>
    </form>
  );
}

/** The foot of the panel holds one part that takes its whole width. */
function Footer({ chat, room }: { chat: ChatController; room: Room }) {
  if (room.closed_at) {
    return (
      <Cell grow>
        <Cluster gap="md" justify="between">
          <Text variant="muted">The room is closed; its history stays readable.</Text>
          <Button variant="outline" disabled={chat.busy !== null} onClick={() => void chat.reopen(room)}>Reopen</Button>
        </Cluster>
      </Cell>
    );
  }
  return <Cell grow>{chat.mine[room.room_id] ? <Composer chat={chat} room={room} /> : <Join chat={chat} room={room} />}</Cell>;
}

/** The menu of the room: close it, or reopen and delete it, and stop the service. */
function RoomMenu({ c, chat, room }: { c: Controller; chat: ChatController; room: Room }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="outline" size="icon-sm" aria-label="More about the room" title="More about the room"><Icon name="more" /></Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {room.closed_at
          ? <DropdownMenuItem disabled={chat.busy !== null} onSelect={() => void chat.reopen(room)}>Reopen the room</DropdownMenuItem>
          : <DropdownMenuItem disabled={chat.busy !== null} onSelect={() => void chat.closeRoom(room)}>Close the room</DropdownMenuItem>}
        {room.closed_at ? <DropdownMenuItem disabled={chat.busy !== null} onSelect={() => void chat.deleteRoom(room)}>Delete the room…</DropdownMenuItem> : null}
        <DropdownMenuSeparator />
        <DropdownMenuItem disabled={chat.busy !== null} onSelect={() => chat.stopService()}>Stop the service…</DropdownMenuItem>
        <DropdownMenuItem onSelect={() => c.open({ kind: 'new-room' })}>New room…</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function ChatScreen() {
  const c = useController();
  const chat = c.chat;
  useStore(chat);
  const [panes, setPanes] = useState<1 | 2>(2);
  const both = panes === 2;
  // On a narrow frame the filters fold into one row, so that the events keep the room; Ctrl+F unfolds them.
  const narrow = useAppShell().sidebar === 'drawer';
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [filterAsked, setFilterAsked] = useState(false);
  useEffect(() => {
    if (!narrow || filtersOpen) return;
    c.focusChatFilter = () => { setFilterAsked(true); setFiltersOpen(true); };
    return () => { c.focusChatFilter = () => {}; };
  }, [c, narrow, filtersOpen]);
  if (!chat.running) return <Off chat={chat} />;
  const room = chat.current();
  if (!room) {
    const opening = 'Open a room, and the agents you launch into it meet there.';
    return <Empty fill title="No room yet" description={chat.status?.message ? <Column gap="sm" align="center"><Text as="p">{opening}</Text><OtherVersion chat={chat} /></Column> : opening} action={<Button variant="outline" onClick={() => c.open({ kind: 'new-room' })}><Icon name="plus" />New room</Button>} />;
  }
  const shown = chat.shown();
  const body = chat.events.length ? (
    <SplitPane
      start={shown.length ? <Feed chat={chat} follow={both} /> : <Empty fill title="Nothing in this room matches the filter" action={<Button variant="outline" onClick={() => chat.clearFilter()}>Clear the filter</Button>} />}
      startLabel="Events of the room"
      endLabel="Who wrote to whom"
      label="Resize the events of the room"
      storageKey="mukade.split.chat"
      defaultSize={460}
      minStart={320}
      minEnd={360}
      show={chat.view === 'graph' ? 'end' : 'start'}
      onPanesChange={setPanes}
    >
      <Graph chat={chat} />
    </SplitPane>
  ) : <Empty fill title={chat.text ? 'No message matches the filter' : 'No events yet'} action={chat.text ? <Button variant="outline" onClick={() => chat.clearFilter()}>Clear the filter</Button> : undefined} />;
  return (
    <Panel
      title={room.name}
      subtitle={<>{plural(chat.events.length, 'event', 'events')}{chat.filtered ? ` · ${shown.length} shown` : ''}{room.closed_at ? ' · closed' : ''}</>}
      actions={(
        <Cluster gap="sm">
          {room.closed_at ? <Badge>closed</Badge> : null}
          {both ? null : (
            <ToggleGroup aria-label="View of the room" value={chat.view} onValueChange={(value) => chat.setView(value as ChatViewId)}>
              {CHAT_VIEWS.map((view) => <ToggleGroupItem key={view} value={view}>{VIEW_LABEL[view]}</ToggleGroupItem>)}
            </ToggleGroup>
          )}
          <Button variant="outline" size="sm" onClick={() => chat.setMembersOpen(true)}><Icon name="contacts" />Members</Button>
          <Button variant="outline" size="sm" disabled={!!room.closed_at} title={`Run an agent in ${room.name}, in a new terminal`} onClick={() => c.open({ kind: 'launch' })}><Icon name="code" />Launch agent</Button>
          <RoomMenu c={c} chat={chat} room={room} />
        </Cluster>
      )}
      tools={(
        // One part that takes the row's whole width, as the foot's.
        <Cell grow>
          <Column gap="sm">
            {narrow ? (
              <Disclosure
                label="Filter"
                summary={chat.filtered ? `${shown.length} shown` : undefined}
                open={filtersOpen}
                onOpenChange={(open) => { setFiltersOpen(open); if (!open) setFilterAsked(false); }}
              >
                {filtersOpen ? <Filters chat={chat} focusNow={filterAsked} /> : null}
              </Disclosure>
            ) : <Filters chat={chat} />}
            {both || chat.view !== 'feed' ? <Replay chat={chat} /> : null}
            <OtherVersion chat={chat} />
            {chat.error ? <Note tone="error" title={chat.error} /> : null}
            {chat.busy && chat.busy !== 'sending' ? <Text variant="muted" role="status">{chat.busy}…</Text> : null}
          </Column>
        </Cell>
      )}
      footer={<Footer chat={chat} room={room} />}
    >
      {body}
    </Panel>
  );
}
