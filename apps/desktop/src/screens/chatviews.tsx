// Messages stay plain text. The replay and its graph use the same event selection and filter.
import { useEffect, useMemo, useRef } from 'react';
import { AvatarGroup, CopyButton, Empty, ItemRow, Message, ResponseFeedback } from '@acaprino/sigrid/components';
import { GraphCanvas, GraphLegend, type GraphEdge, type GraphLegendEntry, type GraphNode } from '@acaprino/sigrid/graph';
import { VirtualConversation, type VirtualConversationHandle } from '@acaprino/sigrid/virtual';
import { Badge, Button, Cluster, Column, Icon, Spacer, Text } from '@acaprino/sigrid/primitives';
import type { ChatController } from '../chatcontroller.ts';
import {
  activeTask, actorOf, eventLine, rolesThrough, type Instruction, instructions, linesUpTo, mentionRanges, presentAt, recipientsOf, segments, type Segment,
} from '../chatmodel.ts';
import { clockTime, shortTime } from '../time.ts';
import type { ChatEvent, Member } from '../types.ts';
import { HarnessMark, logoOf } from './mark.tsx';

const nameOf = (id: string | null, members: Member[]): string => members.find((member) => member.member_id === id)?.name ?? id ?? 'someone';
const actorName = (event: ChatEvent): string => (event.actor.type === 'member' ? event.actor.name : 'local admin');
const clock = (event: ChatEvent): string => clockTime(event.timestamp);
const namesOf = (members: Member[]): Map<string, string> => new Map(members.map((member) => [member.member_id, member.name]));

// --- the feed ----------------------------------------------------------------------------------------

/** A message's text, its known mentions in strong type. */
function Words({ text, members }: { text: string; members: Member[] }) {
  const parts: React.ReactNode[] = [];
  let at = 0;
  for (const { start, end, name } of mentionRanges(text)) {
    const known = name === 'all' || members.some((member) => member.name === name);
    if (!known) continue;
    parts.push(text.slice(at, start), <Text key={start} variant="strong">{text.slice(start, end)}</Text>);
    at = end;
  }
  parts.push(text.slice(at));
  return <Text as="p" variant="soft" pre>{parts}</Text>;
}

/** One event as the feed shows it: a message as a `Message`, any other event as a line of soft text. */
function FeedItem({ event, chat, states }: { event: ChatEvent; chat: ChatController; states: Instruction[] }) {
  const members = chat.members;
  if (event.kind !== 'message') {
    return <Text variant="soft">{clock(event)} · #{event.event_id} · {eventLine(event, namesOf(members)).text}</Text>;
  }
  const mine = chat.room ? chat.mine[chat.room]?.member_id ?? null : null;
  const member = members.find((one) => one.member_id === actorOf(event));
  const recipients = recipientsOf(event, members);
  const to = recipients.map((id) => nameOf(id, members));
  const unanswered = recipients.filter(id => chat.unanswered.get(id)?.event_id === event.event_id);
  const host = event.actor.type === 'member' && (event.actor.host || member?.host);
  const own = actorOf(event) === mine || Boolean(host);
  const body = String(event.payload.text ?? '');
  const explicit = to.filter(name => !body.includes('@' + name));
  return (
    <Message from={own ? 'user' : 'assistant'} name={actorName(event)}
      avatar={own ? undefined : <HarnessMark harness={member?.harness ?? 'other'} size="md" />}>
      <Column gap="xs">
        <Cluster gap="xs">
          <Text variant="strong">{actorName(event)}</Text>
          <Text variant="note">{event.actor.type === 'member' && event.actor.role ? event.actor.role + ' · ' : ''}{shortTime(event.timestamp)} · #{event.event_id}</Text>
          {states.map(state => (
            <Badge key={state.worker.member_id} tone={state.state === 'done' ? 'success' : state.state === 'blocked' ? 'danger' : 'info'}>
              {state.worker.name} · {state.state}
            </Badge>
          ))}
          {unanswered.map(id => <Badge key={id} tone="warning">{nameOf(id, members)} · no reply after 1 min</Badge>)}
          <Spacer />
          <Cluster gap="xs" wrap={false}>
            <CopyButton size="sm" value={body} />
            {!own ? <ResponseFeedback value={chat.votes.get(event.room_id + '/' + event.event_id)} onValueChange={vote => chat.rate(event, vote)} /> : null}
            <Button variant="ghost" size="icon-sm" aria-label={'Replay from #' + event.event_id} title="Show in replay"
              onClick={() => chat.replay(event.event_id)}><Icon name="graph" /></Button>
          </Cluster>
        </Cluster>
        <Words text={body} members={members} />
        {explicit.length ? <Text variant="muted">To {explicit.join(', ')}</Text> : null}
      </Column>
    </Message>
  );
}

/** Hide room administration in the conversation unless the person explicitly filtered it in. */
export function conversation(chat: ChatController): ChatEvent[] {
  const events = chat.shown();
  return chat.filtered ? events : events.filter(e => e.kind === 'message' || (e.kind === 'signal' && e.payload.signal === 'blocked'));
}

export function Feed({ chat, shown, tasks }: { chat: ChatController; shown: ChatEvent[]; tasks: Instruction[] }) {
  const handle = useRef<VirtualConversationHandle>(null);
  const target = chat.scrollTo;
  useEffect(() => {
    if (target === null) return;
    const at = shown.findIndex(event => event.event_id === target);
    if (at >= 0) { handle.current?.scrollToIndex(at, 'center'); chat.scrollTo = null; }
  }, [chat, target, shown]);
  const byEvent = new Map<string, Instruction[]>();
  for (const task of tasks) {
    const id = task.event.event_id;
    if (!byEvent.has(id)) byEvent.set(id, []);
    byEvent.get(id)!.push(task);
  }
  return (
    <Column fill pad="sm">
      <VirtualConversation label="Conversation" ref={handle} count={shown.length} rowKey={index => shown[index]!.event_id} estimateSize={100}
        empty={<Empty title="No messages yet" description="Replay shows the full room history." />}>
        {index => <FeedItem event={shown[index]!} chat={chat} states={byEvent.get(shown[index]!.event_id) ?? []} />}
      </VirtualConversation>
    </Column>
  );
}

export function RoomStatus({ chat, compact }: { chat: ChatController; compact: boolean }) {
  const at = chat.view === 'graph' ? chat.selected()?.timestamp : undefined;
  const members = chat.members.filter(m => at ? m.joined_at <= at && (!m.left_at || m.left_at > at) : !m.left_at);
  const pending = useMemo(() => instructions(chat.events, chat.members).filter(activeTask), [chat.events, chat.members]);
  const replay = chat.view === 'graph';
  return (
    <>
      {chat.current()?.closed_at ? <Badge>Closed</Badge> : replay ? <Badge tone="info">Replay</Badge> : <Badge tone="success">Live</Badge>}
      {!compact ? <AvatarGroup label="Room members" size="xs" max={3} items={members.map(m => ({ name: m.name, src: logoOf(m.harness) }))} /> : null}
      <Text truncate>{members.length} {members.length === 1 ? 'member' : 'members'}</Text>
      <Spacer />
      {pending.length && !chat.current()?.closed_at ? (
        <Button variant="ghost" size="sm" onClick={() => chat.replay(pending[0].event.event_id)}>
          <Icon name="history" />{pending.length} pending · #{pending[0].event.event_id}
        </Button>
      ) : null}
    </>
  );
}

export function EventList({ chat, events }: { chat: ChatController; events: ChatEvent[] }) {
  const log = useRef<VirtualConversationHandle>(null);
  const selected = chat.selected();
  const names = namesOf(chat.members);
  const at = selected ? events.indexOf(selected) : -1;
  useEffect(() => {
    if (at >= 0) log.current?.scrollToIndex(at, 'center');
  }, [at, events.length]);
  return (
    <Column fill>
      <VirtualConversation ref={log} label="Room history" count={events.length} estimateSize={72}
        rowKey={i => events[i].event_id}>
        {i => {
          const event = events[i];
          const actor = chat.members.find(m => m.member_id === actorOf(event));
          return <ItemRow title={actorName(event)} leading={<HarnessMark harness={actor?.harness ?? 'other'} />}
            meta={'#' + event.event_id} description={eventLine(event, names).text} wrapDescription={selected === event}
            current={selected === event} onClick={() => chat.choose(event.event_id)} />;
        }}
      </VirtualConversation>
    </Column>
  );
}

// --- the graph ---------------------------------------------------------------------------------------

const LINE: Record<Segment['type'], { label: string; style: NonNullable<GraphEdge['style']>; tone: NonNullable<GraphEdge['tone']> }> = {
  msg: { label: 'message', style: 'solid', tone: 'default' },
  done: { label: 'signal done', style: 'solid', tone: 'accent' },
  blocked: { label: 'blocked', style: 'dashed', tone: 'destructive' },
  obs: { label: 'observation', style: 'dotted', tone: 'default' },
};

/** Who wrote to whom up to the selected event: the members present then around «everyone», a line per pair and kind (counted), and the lines of the selected event in the accent. */
export function Graph({ chat }: { chat: ChatController }) {
  const { events, members } = chat;
  const selected = chat.selected();
  const at = selected ? events.indexOf(selected) : events.length - 1;
  const current = events[at];
  const mine = chat.room ? chat.mine[chat.room]?.member_id ?? null : null;
  const filter = chat.filter();
  const { nodes, edges, legend } = useMemo(() => {
    const roles = rolesThrough(events, at);
    const present = current ? presentAt(members, current.timestamp) : [];
    const here = new Set(present.map((one) => one.member.member_id));
    const lines = current ? linesUpTo(events, at, members, filter) : [];
    const now = current ? segments(current, events, members) : [];
    const key = (segment: Segment) => `${[segment.from, segment.to].sort().join('|')}|${segment.type}`;
    const nowKeys = new Set(now.map(key));
    const used = lines.filter((line) => (line.from === 'hub' || here.has(line.from)) && (line.to === 'hub' || here.has(line.to)));
    const graphNodes: GraphNode[] = present.map(({ member, left }) => ({
      id: member.member_id,
      label: member.name,
      detail: [roles.get(member.member_id) ?? member.role, left ? 'left' : member.member_id === mine ? 'you' : ''].filter(Boolean).join(' · '),
      image: logoOf(member.harness),
      icon: logoOf(member.harness) ? undefined : 'device',
    }));
    if (used.some((line) => line.from === 'hub' || line.to === 'hub')) graphNodes.push({ id: 'hub', label: 'everyone', icon: 'globe' });
    const graphEdges: GraphEdge[] = used.map((line) => ({
      id: key(line),
      from: line.from,
      to: line.to,
      kind: 'link',
      directed: true,
      label: line.count > 1 ? `×${line.count}` : undefined,
      style: LINE[line.type].style,
      tone: LINE[line.type].tone,
      path: nowKeys.has(key(line)) || undefined,
    }));
    const count = (type: Segment['type']) => used.filter((line) => line.type === type).reduce((sum, line) => sum + line.count, 0);
    const entries: GraphLegendEntry[] = (Object.keys(LINE) as Segment['type'][]).map((type) => ({ label: LINE[type].label, style: LINE[type].style, tone: LINE[type].tone, count: count(type) }));
    return { nodes: graphNodes, edges: graphEdges, legend: entries };
  }, [events, members, current, at, filter.kinds, filter.members, filter.events, mine]);
  return (
    <Column fill>
      <Column fill>
        <GraphCanvas
          aria-label={current ? `Who wrote to whom, up to event ${at + 1} of ${events.length}` : 'Who wrote to whom'}
          model="graph"
          fill
          nodes={nodes}
          edges={edges}
          layoutKey={members.map((member) => member.member_id).join(',')}
          selected={chat.openMember}
          onSelect={(id) => { if (id !== null && id !== 'hub') chat.toggleMember(id); }}
        />
      </Column>
      <Column pad="sm"><GraphLegend aria-label="Kinds of line" entries={legend} /></Column>
    </Column>
  );
}
