// The members of the open room and the instructions leads gave, in Sigrid's `Inspector` (docked in the chat while the service runs; a
// drawer under 1000px, opened from the room's Members button or from a member of the graph). A member opens its details in place: its
// harness, its session and when it joined, with what can be done with it (address it, show its session).
import { DescriptionList, ItemList, ItemRow } from '@acaprino/sigrid/components';
import { Inspector, useAppShell } from '@acaprino/sigrid/layout';
import { Badge, Button, Cluster, Column, Section, Text } from '@acaprino/sigrid/primitives';
import { canManage, canReceive, harnessKey, instructions, memberState } from '../chatmodel.ts';
import type { ChatController } from '../chatcontroller.ts';
import type { Controller } from '../controller.ts';
import { longTime, shortTime } from '../time.ts';
import type { Member } from '../types.ts';
import { useController, useDocked, useStore } from './hooks.ts';
import { HarnessMark } from './mark.tsx';

function MemberDetails({ c, chat, member, mine }: { c: Controller; chat: ChatController; member: Member; mine: boolean }) {
  const session = member.session;
  const room = chat.current();
  const unanswered = chat.unanswered.get(member.member_id);
  return (
    <Column gap="sm">
      <DescriptionList
        aria-label={`Details of ${member.name}`}
        items={[
          { name: 'Harness', value: member.harness },
          member.launch_state ? { name: 'Status', value: memberState(member) } : null,
          unanswered ? { name: 'No reply since', value: longTime(unanswered.timestamp) } : null,
          { name: 'Session', value: session ? session.id : 'not bound', code: Boolean(session) },
          session?.cwd ? { name: 'Folder', value: session.cwd, code: true } : null,
          { name: 'Joined', value: longTime(member.joined_at) },
          member.last_command_at ? { name: 'Last command', value: longTime(member.last_command_at) } : null,
          member.left_at ? { name: 'Left', value: longTime(member.left_at) } : null,
        ]}
      />
      <Cluster gap="sm">
        {!mine && !room?.closed_at && canReceive(member) ? <Button variant="outline" size="sm" title="Address it in the message" onClick={() => { chat.setView('feed'); chat.mention(member); if (!c.docked) chat.setMembersOpen(false); }}>Mention</Button> : null}
        {session ? (
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              const installation = c.state.installations.find((item) => item.harness === harnessKey(session.harness) && !item.scanned) ?? c.state.installations.find((item) => item.harness === harnessKey(session.harness));
              if (!installation) { c.report(`${session.id} is not listed here`, true); return; }
              void c.revealSession(installation.key, session.id, false);
            }}
          >Show session</Button>
        ) : null}
        {room && canManage(room, chat.members, chat.mine[room.room_id]?.member_id, member) ? (
          <Button variant="outline" size="sm" disabled={!!chat.busy} onClick={() => chat.confirmRetire(member)}>Retire member…</Button>
        ) : null}
      </Cluster>
    </Column>
  );
}

export function MembersInspector() {
  const c = useController();
  const chat = c.chat;
  useStore(chat);
  const layout = useAppShell();
  const room = chat.current();
  const docked = layout.inspector === 'docked';
  const open = chat.membersOpen ?? false;
  useDocked(c, docked);
  const mine = room ? chat.mine[room.room_id] : undefined;
  const opened = chat.members.find((member) => member.member_id === chat.openMember);
  const owed = instructions(chat.events, chat.members).reverse();
  return (
    <Inspector title="Members" open={open} onOpenChange={(next) => chat.setMembersOpen(next)}>
      <Column gap="lg">
        {chat.members.length ? (
          <ItemList aria-label="Members">
            {chat.members.map((member) => {
              const isMine = mine?.member_id === member.member_id;
              const state = memberState(member) ?? (member.last_command_at ? `Last command ${shortTime(member.last_command_at)}` : 'Joined');
              return (
                <ItemRow
                  key={member.member_id}
                  title={member.name}
                  description={state}
                  wrapDescription
                  leading={<HarnessMark harness={member.harness} />}
                  meta={member.role}
                  end={isMine ? <Badge tone="info">you</Badge> : member.host ? <Badge variant="secondary">user</Badge>
                    : chat.unanswered.has(member.member_id) ? <Badge tone="warning">No reply</Badge> : undefined}
                  current={chat.openMember === member.member_id}
                  onClick={() => chat.toggleMember(member.member_id)}
                />
              );
            })}
          </ItemList>
        ) : <Text variant="muted">{room ? 'Nobody joined yet.' : ''}</Text>}
        {opened ? (
          <Section title={opened.name} level={3} icon={<HarnessMark harness={opened.harness} />}>
            <MemberDetails c={c} chat={chat} member={opened} mine={mine?.member_id === opened.member_id} />
          </Section>
        ) : null}
        <Section title={`Instructions · ${owed.length}`} level={3}>
          {owed.length ? (
            <ItemList aria-label="Instructions">
              {owed.map((one) => (
                <ItemRow
                  key={one.event.event_id + '/' + one.worker.member_id}
                  title={<><Text variant="strong">{one.worker.name}</Text> {String(one.event.payload.text ?? '')}</>}
                  meta={`#${one.event.event_id}`}
                  end={<Badge tone={one.state === 'done' ? 'success' : one.state === 'blocked' ? 'danger' : 'info'}>{one.state}</Badge>}
                  onClick={() => { chat.replay(one.event.event_id); if (!docked) chat.setMembersOpen(false); }}
                />
              ))}
            </ItemList>
          ) : <Text variant="muted">A lead’s message to a worker shows here, with what the worker signalled.</Text>}
        </Section>
      </Column>
    </Inspector>
  );
}
