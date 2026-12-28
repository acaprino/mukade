// Search everything (Ctrl+Shift+F). Arrow keys choose a result and Enter opens it.
import { useEffect, useMemo, useState } from 'react';
import { Dialog, ItemList, ItemRow, SearchField } from '@acaprino/sigrid/components';
import { Button, Column, Heading, Progress, Spacer, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { api, errorText } from '../api.ts';
import { chatIndex } from '../chatindex.ts';
import { mergeEvents, serviceError } from '../chatmodel.ts';
import type { Controller } from '../controller.ts';
import { shortTime } from '../time.ts';
import { plural } from '../tree.ts';
import type { ChatEvent, Room } from '../types.ts';
import { entryDocument, eventDocument, roomDocument, sessionDocument } from '../search/client.ts';
import type { Document } from '../search/rank.ts';
import { useRanked } from '../search/useRanked.ts';
import { guides, pages, topics } from './guides.ts';
import { HarnessMark } from './mark.tsx';

const SCOPES = [['all', 'All'], ['rooms', 'Rooms'], ['members', 'Members'], ['messages', 'Messages'], ['sessions', 'Sessions'], ['help', 'Help']] as const;
type Scope = (typeof SCOPES)[number][0];
/** Results per group when every group is shown; a scope of one group shows more. */
const FEW = 5;
const MANY = 40;
/** Rooms whose messages are searched, open ones first. */
const MESSAGE_ROOMS = 20;

interface Result { id: string; group: string; title: string; mark?: string; detail: string; open(): void }

type ItemScope = Exclude<Scope, 'all'>;
type Item = { scope: ItemScope; document: Document; result(): Result };

function message(c: Controller, room: Room, event: ChatEvent): Item {
  const who = event.actor.type === 'member' ? event.actor.name : 'local admin';
  const chat = c.chat;
  return { scope: 'messages', document: eventDocument(event), result: () => ({ id: `event:${room.room_id}:${event.event_id}`, group: 'Messages', title: String(event.payload.text ?? '').slice(0, 160), detail: `${who} in ${room.name} · ${shortTime(event.timestamp)}`, open: () => chat.openRoom(room.room_id, { event: event.event_id }) }) };
}

// Reuse the same snapshot as the query changes. Read session metadata only, plus
// the conversation the user already has open. Do not crawl private transcripts.
async function sources(c: Controller, scope: Scope) {
  const items: Item[] = [];
  const more: Room[] = [];
  const errors: string[] = [];
  const wants = (group: Scope) => scope === 'all' || scope === group;
  const chat = c.chat;
  if (wants('help')) topics.forEach((topic, i) => items.push({ scope: 'help', document: guides[i], result: () => ({
    id: 'topic:' + i, group: 'Help', title: topic.command ?? topic.heading, detail: pages.get(topic.path)!.name,
    open: () => {
      const location = topic.path + topic.anchor;
      // Help opened once stays in the page and is told; its first visit starts from these.
      c.helpPage = location;
      c.helpCommand = topic.command;
      c.openTopic?.(location, topic.command);
      if (c.state.view !== 'help') c.chooseView('help');
    },
  }) }));
  const reader = c.state.reader;
  if (wants('sessions') && reader?.transcript) {
    for (const entry of reader.transcript.entries) {
      const document = entryDocument(entry);
      items.push({ scope: 'sessions', document, result: () => ({
        id: 'turn:' + entry.id, group: 'Open conversation', title: document.text.slice(0, 160) || entry.kind,
        detail: (reader.transcript?.title ?? reader.id) + ' · ' + shortTime(entry.time),
        open: () => {
          const now = c.state.reader;
          if (now?.key !== reader.key || now.id !== reader.id) return;
          now.jumpTo = entry.id;
          c.switchView('sessions');
          c.setTab('conversation');
          c.state.sessionOpen = true;
          c.touch();
        },
      }) });
    }
  }
  const sessions = wants('sessions') ? c.state.installations.filter(item => item.count > 0).map(async item => {
    try {
      const rows = item.key === c.state.installation && c.state.sessionsRead.kind === 'ready'
        ? c.state.rows
        : await api.sessions(item.key);
      for (const row of rows) items.push({ scope: 'sessions', document: sessionDocument(row), result: () => ({ id: `session:${item.key}:${row.id}`, group: 'Sessions', title: row.title ?? row.id, mark: item.harness, detail: `${item.label} · ${row.cwd ?? ''} · ${shortTime(row.updated)}`, open: () => { void c.revealSession(item.key, row.id, false); } }) });
    } catch { errors.push(item.label + ' unavailable'); }
  }) : [];
  try {
    const index = wants('rooms') || wants('members') || wants('messages') ? await chatIndex() : null;
    if (index && wants('rooms')) {
      for (const room of index.rooms) items.push({
        scope: 'rooms',
        document: roomDocument(room), result: () => ({ id: `room:${room.room_id}`, group: 'Rooms', title: room.name, detail: `${room.closed_at ? 'closed' : 'open'} · ${plural(room.members, 'member', 'members')}`, open: () => chat.openRoom(room.room_id) }),
      });
    }
    if (index && wants('members')) {
      for (const { room, member } of index.members) items.push({
        scope: 'members',
        document: { text: member.name, labels: [member.role], extra: [member.role, member.harness, member.member_id].join('\n') },
        result: () => ({ id: `member:${room.room_id}:${member.member_id}`, group: 'Members', title: member.name, mark: member.harness, detail: `${member.role} in ${room.name}${member.left_at ? ' · left' : ''}`, open: () => chat.openRoom(room.room_id, { member: member.member_id }) }),
      });
    }
    if (index && wants('messages')) {
      const rooms = [...index.rooms].sort((a, b) => Number(!!a.closed_at) - Number(!!b.closed_at)).slice(0, MESSAGE_ROOMS);
      await Promise.all(rooms.map(async room => {
        const page = await api.chatLedger(room.room_id).catch(() => null);
        if (!page) { errors.push(room.name + ' unavailable'); return; }
        if (page.next_cursor) more.push(room);
        const events = mergeEvents(chat.room === room.room_id ? chat.events : [], page.items);
        for (const event of events.reverse()) if (event.kind === 'message') items.push(message(c, room, event));
      }));
    }
  } catch (error) {
    errors.push(serviceError(errorText(error)).text);
  }
  await Promise.all(sessions);
  return { scope, items, more, errors, documents: items.map(item => item.document) };
}

const empty: Document[] = [];

export function SearchDialog({ c }: { c: Controller }) {
  const [query, setQuery] = useState('');
  const [scope, setScope] = useState<Scope>('all');
  const [active, setActive] = useState(0);
  const [snapshot, setSnapshot] = useState<Awaited<ReturnType<typeof sources>>>();
  const [extra, setExtra] = useState<{ query: string; results: Result[] }>();
  const text = query.trim();
  const data = useMemo(() => {
    if (!snapshot) return undefined;
    if (snapshot.scope === scope) return snapshot;
    if (snapshot.scope === 'all' && scope !== 'all') {
      const items = snapshot.items.filter((item) => item.scope === scope);
      return {
        scope,
        items,
        more: scope === 'messages' ? snapshot.more : [],
        errors: snapshot.errors,
        documents: items.map((item) => item.document),
      };
    }
    return undefined;
  }, [snapshot, scope]);
  const reading = !!text && !data;
  useEffect(() => {
    if (!reading) return;
    let current = true;
    const timer = window.setTimeout(() => {
      void sources(c, scope).then(value => { if (current) setSnapshot(value); });
    }, 100);
    return () => { current = false; window.clearTimeout(timer); };
  }, [c, scope, reading]);
  const ranked = useRanked(data?.documents ?? empty, text);

  // The local service can also find exact matches beyond the cached page.
  useEffect(() => {
    setExtra(undefined);
    const phrase = text.replace(/^"(.*)"$/, '$1').trim();
    if (!phrase || !data?.more.length) return;
    let current = true;
    const timer = window.setTimeout(async () => {
      const pages = await Promise.all(data.more.map(async room => {
        const page = await api.chatLedger(room.room_id, { text: phrase }).catch(() => null);
        return (page?.items ?? []).filter(e => e.kind === 'message').reverse().map(e => message(c, room, e).result());
      }));
      if (current) setExtra({ query: text, results: pages.flat() });
    }, 250);
    return () => { current = false; window.clearTimeout(timer); };
  }, [c, data, text]);

  const results = useMemo(() => {
    const byGroup = new Map<string, Map<string, Result>>();
    function add(row: Result) {
      const group = byGroup.get(row.group) ?? new Map<string, Result>();
      if (group.size < (scope === 'all' ? FEW : MANY)) group.set(row.id, row);
      byGroup.set(row.group, group);
    }
    if (data && ranked) for (const i of ranked.hits) add(data.items[i].result());
    if (data?.more.length && extra?.query === text) for (const result of extra.results) add(result);
    // Keep arrow navigation in displayed order.
    return [...byGroup.values()].flatMap(group => [...group.values()]);
  }, [data, ranked, extra, text, scope]);
  useEffect(() => { setActive(0); }, [results]);
  const deep = !!data?.more.length && !!text.replace(/^"(.*)"$/, '$1').trim() && extra?.query !== text;
  const busy = reading || deep || (!!text && !!data?.items.length && (!ranked || ranked.mode === 'loading'));
  const note = !text ? 'Search by meaning or keywords. Use double quotes for a phrase.' : [
    results.length ? plural(results.length, 'result', 'results') : busy ? 'Searching…' : 'Nothing found.',
    results.length && scope === 'all' ? 'Up to ' + FEW + ' per group' : '',
    ranked?.mode === 'lexical' ? 'BM25 only' : ranked?.mode === 'hybrid' ? 'Semantic + BM25' : '',
    ...(data?.errors ?? []),
  ].filter(Boolean).join(' · ');

  const open = (result: Result | undefined): void => {
    if (!result) return;
    c.close();
    result.open();
  };
  const groups = [...new Set(results.map((result) => result.group))];
  return (
    <Dialog open onOpenChange={(next) => { if (!next) c.close(); }} title="Search everything" description="Help, chat, session listings and the open conversation" width="xl" footer={<><Text variant="muted">↑ ↓ move · Enter open</Text><Spacer /><Button variant="outline" onClick={() => c.close()}>Close</Button></>}>
      <Column gap="md">
        <SearchField
          autoFocus
          aria-label="Search everything"
          placeholder="Search by topic, command or ID"
          value={query}
          onValueChange={setQuery}
          onKeyDown={(event) => {
            if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
              event.preventDefault();
              if (results.length) setActive((at) => (at + (event.key === 'ArrowDown' ? 1 : -1) + results.length) % results.length);
            } else if (event.key === 'Enter') {
              event.preventDefault();
              open(results[active]);
            }
          }}
        />
        <ToggleGroup aria-label="Search in" value={scope} onValueChange={(value) => setScope(value as Scope)}>
          {SCOPES.map(([value, label]) => <ToggleGroupItem key={value} value={value}>{label}</ToggleGroupItem>)}
        </ToggleGroup>
        {busy ? <Progress inline aria-label="Searching" value={null} /> : null}
        <Text variant="muted" role="status">{note}</Text>
        {groups.map((group) => (
          <Column key={group} gap="xs">
            <Heading size="label" level={3}>{group}</Heading>
            <ItemList aria-label={group}>
              {results.filter((result) => result.group === group).map((result) => (
                <ItemRow
                  key={result.id}
                  title={result.title}
                  description={result.detail}
                  leading={result.mark ? <HarnessMark harness={result.mark} /> : undefined}
                  current={results[active]?.id === result.id}
                  onClick={() => open(result)}
                />
              ))}
            </ItemList>
          </Column>
        ))}
      </Column>
    </Dialog>
  );
}
