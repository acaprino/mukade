// The current roster and the recent events that connect it. A link is an exchange, not a reporting line.
import { useEffect, useMemo, useRef, useState } from 'react';
import { useMedia } from '@acaprino/sigrid';
import { Dialog, Empty, ItemList, ItemRow, PermissionRequest } from '@acaprino/sigrid/components';
import { GraphCanvas, GraphLegend, type GraphCanvasHandle, type GraphEdge, type GraphNode } from '@acaprino/sigrid/graph';
import { Panel, SplitPane } from '@acaprino/sigrid/layout';
import { Badge, Button, Cluster, Column, Icon, Section, Spacer, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { HARNESSES, type ChatController } from '../chatcontroller.ts';
import { ROOM_ROLES as roles, canManage, canReceive, eventLine, instructions, memberState, relationTime, swarmLinks, type Relation } from '../chatmodel.ts';
import { shortTime } from '../time.ts';
import type { Member, Room } from '../types.ts';
import { HarnessMark, logoOf } from './mark.tsx';

const title = (role: string) => roles.find(([id]) => id === role)?.[1] ?? role;
const styles = {
  task: { label: 'Task', style: 'solid', tone: 'accent' },
  message: { label: 'Message', style: 'dashed', tone: 'default' },
  observe: { label: 'Observation', style: 'dotted', tone: 'default' },
} as const;
const caption = (link: Relation) => styles[link.kind].label + (link.event ? ' #' + link.event.event_id : ' · ' + shortTime(link.at));
const edgeId = (link: Relation) => link.from + '/' + link.to;

function AgentPermissions({ member, chat, room, links, narrow }: {
  member: Member; chat: ChatController; room: Room; links: Relation[]; narrow: boolean;
}) {
  const [proposed, propose] = useState<string | null>(null);
  const mine = chat.mine[room.room_id];
  const editable = canManage(room, chat.members, mine?.member_id, member);
  const selected = proposed ?? member.role;
  const details = roles.find(([role]) => role === selected)?.[2];
  const names = new Map(chat.members.map(m => [m.member_id, m.name]));
  const relevant = links.filter(link => link.from === member.member_id || link.to === member.member_id)
    .sort((a, b) => relationTime(b).localeCompare(relationTime(a)));
  const link = relevant.find(r => r.kind === 'task') ?? relevant[0];
  const direction = link && (link.from === member.member_id ? 'To ' + names.get(link.to) : 'From ' + names.get(link.from));
  const event = link?.event;
  const replay = event && (
    <Button size="sm" variant="outline" onClick={() => chat.replay(event.event_id)}>
      <Icon name="history" />Replay #{event.event_id}
    </Button>
  );
  const note = room.closed_at ? 'Closed room · read only' : member.host ? 'Host members cannot be reassigned.' :
    editable ? 'Select a role to review the change.' : 'Join the conversation as host to change roles.';
  const status = memberState(member);
  const unanswered = chat.unanswered.get(member.member_id);
  const reply = unanswered ? <Text tone="warning">No reply to #{unanswered.event_id} after 1 min</Text> : null;
  // Kept in the page while it is closed, so that it gives the focus back.
  const approval = editable ? (
    <Dialog open={proposed !== null && proposed !== member.role} title="Review permissions" onOpenChange={open => { if (!open) propose(null); }}>
      <PermissionRequest
        title={'Change ' + member.name + ' from ' + title(member.role) + ' to ' + title(selected) + '?'}
        target={room.name + ' · ' + mine.name + ' (host)'} reason={details}
        note="This changes future permissions in this room. Earlier messages and assignments stay in the replay."
        allowLabel={'Apply ' + title(selected)} denyLabel="Cancel" onDeny={() => propose(null)}
        onAllow={() => { propose(null); void chat.setRole(member, selected); }}
      />
    </Dialog>
  ) : null;
  if (narrow) return (
    <Column gap="sm" pad="md">
      <Cluster gap="sm"><HarnessMark harness={member.harness} /><Text variant="strong">{member.name}</Text>
        <Badge tone="info">{title(member.role)}</Badge><Spacer />{replay}</Cluster>
      <ToggleGroup aria-label="Agent role" value={selected} onValueChange={propose}>
        {roles.map(([id, label]) => <ToggleGroupItem key={id} value={id} disabled={!editable || !!chat.busy}>{label}</ToggleGroupItem>)}
      </ToggleGroup>
      <Text variant="soft">{details}</Text>
      {status ? <Text variant="note">{status}</Text> : null}
      {reply}
      {link ? <Text variant="note">{caption(link)} · {direction}</Text> : null}
      {!editable || !link ? <Text variant="note">{note}</Text> : null}
      {approval}
    </Column>
  );
  return (
    <Panel title={member.name} subtitle={[HARNESSES.find(([id]) => id === member.harness)?.[1] ?? member.harness, status].filter(Boolean).join(' · ')}
      actions={<Badge tone="info">{title(member.role)}</Badge>}>
      <Column gap="lg" pad="md">
        {reply}
        <Section title="Role and permissions" level={3} end={<Badge variant="secondary">{editable ? 'Host only' : 'Read only'}</Badge>}>
          <ItemList aria-label="Agent role">
            {roles.map(([id, label, description]) => (
              <ItemRow key={id} title={label} description={description} wrapDescription current={id === selected}
                onClick={editable && id !== member.role ? () => propose(id) : undefined} disabled={!!chat.busy}
                end={id === selected ? <Icon name="check" /> : undefined} />
            ))}
          </ItemList>
          <Text variant="note">{note}</Text>
        </Section>
        {link ? (
          <Section title={caption(link)} level={3} hairline end={replay}>
            <Cluster gap="sm"><Text variant="strong">{direction}</Text>
              {link.state ? <Badge tone={link.state === 'blocked' ? 'danger' : 'info'}>{link.state}</Badge> : null}
            </Cluster>
            <Text variant="soft">{event ? eventLine(event, names).text : 'Last acknowledged observation. Session contents stay private.'}</Text>
          </Section>
        ) : null}
        {approval}
      </Column>
    </Panel>
  );
}

export function Swarm({ chat, room }: { chat: ChatController; room: Room }) {
  // Where the map (490) and the permissions (324) do not fit side by side, the permissions go under the map.
  const [panes, setPanes] = useState<1 | 2>(2);
  const narrow = panes === 1;
  const tiny = useMedia('(width < 550px)');
  const [picked, pick] = useState<string | null>(null);
  const graph = useRef<GraphCanvasHandle>(null);
  const { members, events } = chat;
  const { links, agents, nodes, edges } = useMemo(() => {
    const links = swarmLinks(events, members, instructions(events, members));
    const connected = new Set(links.flatMap(link => [link.from, link.to]));
    const order = ['lead', 'peer', 'worker', 'observer'];
    const agents = members.filter(m => canReceive(m) && (!m.host || connected.has(m.member_id)))
      .sort((a, b) => order.indexOf(a.role) - order.indexOf(b.role));
    // Give small teams two readable columns. Let GraphCanvas rank a larger graph.
    const small = agents.length <= 4;
    const width = tiny ? 142 : 190;
    const nodes: GraphNode[] = agents.map((agent, index) => ({
      id: agent.member_id, label: agent.name, detail: title(agent.role) + (agent.host ? ' · host' : ''),
      image: logoOf(agent.harness), icon: agent.host ? 'device' : undefined, width, height: 60,
      ...(small ? { x: (index % 2) * (tiny ? 166 : 350), y: Math.floor(index / 2) * (tiny ? 152 : 210) } : {}),
    }));
    const byId = new Map(nodes.map(node => [node.id, node]));
    const edges: GraphEdge[] = links.map(link => {
      const a = byId.get(link.from)!, b = byId.get(link.to)!;
      const beside = small && a.y === b.y;
      const { style, tone } = styles[link.kind];
      return {
        id: edgeId(link), from: a.id, to: b.id, kind: small ? 'link' : 'child', directed: true,
        label: tiny && beside ? undefined : caption(link), labelShown: small ? 'always' : 'chosen', style, tone,
        points: beside ? [
          { x: a.x! + (a.x! < b.x! ? width : 0), y: a.y! + 30 },
          { x: b.x! + (b.x! < a.x! ? width : 0), y: b.y! + 30 },
        ] : undefined,
      };
    });
    return { agents, nodes, edges, links };
  }, [members, events, tiny]);
  const worker = links.find(l => l.kind === 'task')?.to;
  const active = agents.find(m => m.member_id === picked) ?? agents.find(m => m.member_id === worker) ?? agents[0];
  // Keep the inspected agent selected when a role change ends an assignment or reorders the graph.
  const activeId = active?.member_id;
  useEffect(() => { if (activeId) pick(activeId); }, [activeId]);
  const fit = () => window.requestAnimationFrame(() => graph.current?.fit());
  useEffect(() => {
    const frame = fit();
    window.addEventListener('resize', fit);
    return () => { window.cancelAnimationFrame(frame); window.removeEventListener('resize', fit); };
  }, [narrow, tiny]);
  if (!active) return <Empty fill title="No active agents" description="Agents appear here when they join the room." />;
  const detail = <AgentPermissions key={active.member_id + '/' + active.role} member={active} links={links} chat={chat} room={room} narrow={narrow} />;
  const map = (
    <Column fill>
      <GraphCanvas ref={graph} aria-label="Agent roles and direct exchanges" fill model="graph" direction="down"
        search={nodes.length > 4} nodes={nodes} edges={edges} layoutKey={String(tiny) + nodes.map(n => n.id).join(',')}
        selected={active.member_id} onSelect={id => { if (id) pick(id); }}
        onSelectEdge={id => {
          const link = links.find(one => edgeId(one) === id);
          if (link?.event) chat.replay(link.event.event_id);
          else if (link) pick(link.from);
        }} />
      <Column pad="sm"><GraphLegend aria-label="Relationships" entries={Object.values(styles)} /></Column>
    </Column>
  );
  return (
    <SplitPane defaultSize={window.innerWidth - 584} onSizeChange={fit} onPanesChange={setPanes} minStart={490} minEnd={324}
      startLabel={narrow ? 'Agent map and permissions' : 'Agent map'} endLabel="Agent permissions" label="Resize map"
      start={<Column fill>{map}{narrow ? detail : null}</Column>}>{narrow ? null : detail}</SplitPane>
  );
}
