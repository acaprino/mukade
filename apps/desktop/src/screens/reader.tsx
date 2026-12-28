// The tabs of the session about what was said in it (spec F5, §4.3). Conversation is Sigrid's `VirtualConversation`, of which only the
// entries in sight are in the page (a session can hold 10,000 of them), one `Message` per native entry with its reasoning, tool calls
// and results behind rows of their own; it opens at its end, where the conversation is now, and a live session read again keeps the
// place. Raw has the native records of one entry, as pretty JSON. Ask is ask.tsx.
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { VirtualConversation, type VirtualConversationHandle } from '@acaprino/sigrid/virtual';
import { Empty, MarkdownBlocks, Message, Note, Reasoning, SearchField, ToolCall } from '@acaprino/sigrid/components';
import { Badge, Button, Cell, Cluster, Column, Icon, Progress, ScrollArea, Select, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { entryDocument } from '../search/client.ts';
import { useRanked } from '../search/useRanked.ts';
import { clockTime } from '../time.ts';
import { plural } from '../tree.ts';
import type { Block, EntryView, Transcript } from '../types.ts';
import { useAfter, useController } from './hooks.ts';

/** The entry's first role, for its label. */
function leadRole(entry: EntryView): Block['role'] {
  if (entry.kind === 'user') return 'user';
  if (entry.kind === 'compaction') return 'compaction';
  if (entry.kind === 'results') return entry.blocks.some((b) => b.role === 'error') ? 'error' : 'result';
  return entry.blocks.find((b) => b.role === 'assistant')?.role ?? entry.blocks[0]?.role ?? 'assistant';
}

const ROLE_NAME: Record<Block['role'], string> = {
  user: 'You', assistant: 'Assistant', reasoning: 'Reasoning', tool: 'Tool', result: 'Tool result', error: 'Error', attachment: 'File', compaction: 'Compaction',
};

/** Tool input as indented JSON when it is JSON. */
function pretty(text: string): string {
  try { return JSON.stringify(JSON.parse(text), null, 2); } catch { return text; }
}

function timeOf(entry: EntryView): string | undefined {
  if (!entry.time) return undefined;
  return clockTime(entry.time);
}

const CUT = <Text variant="muted">Cut here: the Raw tab has the whole record.</Text>;

function BlockView({ block }: { block: Block }) {
  switch (block.role) {
    case 'user':
      return <Column gap="xs"><Text as="p" variant="soft" pre>{block.text}</Text>{block.cut ? CUT : null}</Column>;
    case 'assistant':
      return <Column gap="xs"><MarkdownBlocks text={block.text} />{block.cut ? CUT : null}</Column>;
    case 'reasoning':
      return <Reasoning>{block.text}</Reasoning>;
    case 'attachment':
      return <Text mono variant="muted">file {block.text}</Text>;
    case 'compaction':
      return <Note tone="info" title="Compaction">{block.text}{block.cut ? CUT : null}</Note>;
    case 'tool':
      return <ToolCall name={block.name ?? 'tool'} input={pretty(block.text)} summary={block.cut ? 'input cut' : undefined} />;
    case 'result': case 'error': {
      const lines = block.text.split('\n').length;
      return (
        <ToolCall
          name={block.role === 'error' ? 'Error' : 'Result'}
          status={block.role === 'error' ? 'error' : 'success'}
          summary={`${lines} line${lines === 1 ? '' : 's'}${block.cut ? ' · cut' : ''}`}
          output={block.text}
        />
      );
    }
  }
}

function Entry({ entry, match, onRaw }: { entry: EntryView; match: boolean; onRaw: () => void }) {
  const role = leadRole(entry);
  const text = entry.blocks.filter((b) => b.role === 'user' || b.role === 'assistant').map((b) => b.text).join('\n\n');
  return (
    <Message
      from={entry.kind === 'user' ? 'user' : 'assistant'}
      name={ROLE_NAME[role]}
      time={timeOf(entry)}
      copyText={text || undefined}
      actions={<>{match ? <Badge tone="info">Match</Badge> : null}<Button variant="ghost" size="icon-sm" aria-label="Show the native records of this entry" title="Show the native records of this entry" onClick={onRaw}><Icon name="code" /></Button></>}
    >
      <Column gap="sm">{entry.blocks.map((block, at) => <BlockView key={at} block={block} />)}</Column>
    </Message>
  );
}

export function Raw() {
  const c = useController();
  const reader = c.state.reader!;
  const entries = reader.transcript?.entries ?? [];
  const first = entries[0]?.id;
  const currentId = entries.some((entry) => entry.id === reader.rawEntry) ? reader.rawEntry : null;
  // Raw opened from the tab, or after turns changed under a selection no longer listed: it starts on the first.
  useEffect(() => { if (!currentId && first) void c.showRaw(first); }, [c, currentId, first]);
  if (!entries.length) {
    return <Empty fill title="This session has no native records" />;
  }
  const options = entries.map((entry) => ({ value: entry.id, label: `${leadRole(entry)} · ${entry.blocks[0]?.text.replace(/\s+/g, ' ').slice(0, 70) ?? ''}` }));
  const records = reader.raw;
  return (
    <Column gap="md" pad="lg" fill>
      <Select aria-label="Native records of" options={options} value={currentId ?? first ?? ''} onValueChange={(id) => void c.showRaw(id)} />
      {records === null
        ? <Progress aria-label="Reading the records" value={null} />
        : <ScrollArea aria-label="Native records"><Text as="div" pre mono>{JSON.stringify(records.length === 1 ? records[0] : records, null, 2)}</Text></ScrollArea>}
    </Column>
  );
}

/** What a tab draws once the conversation of the session is read; until then, that it is being read or why it cannot be. */
export function Read({ children }: { children: (transcript: Transcript) => ReactNode }) {
  const c = useController();
  const reader = c.state.reader;
  const waiting = useAfter(reader !== null && reader.reading);
  if (reader === null) return null;
  const again = reader.error === null ? null : <Button variant="outline" onClick={() => void c.openReader(reader.turns)}>Read it again</Button>;
  if (reader.transcript === null) {
    if (again) return <Empty fill title="The conversation could not be read" description={<Note tone="error" title={reader.error!} actions={again} />} />;
    return waiting ? <Empty fill title="Reading the conversation" action={<Progress inline aria-label="Reading the conversation" value={null} />} /> : null;
  }
  // What was read before stays under the error of a later read.
  return (
    <Column fill>
      {again ? <Column pad="lg"><Note tone="error" title="The conversation could not be read again" actions={again}>{reader.error}</Note></Column> : null}
      {children(reader.transcript)}
    </Column>
  );
}

/** Drawn anew for each session (its `key`), so that a search belongs to the session it was typed for. */
export function Conversation({ transcript }: { transcript: Transcript }) {
  const c = useController();
  const s = c.state;
  const reader = s.reader!;
  const handle = useRef<VirtualConversationHandle>(null);
  const box = useRef<HTMLDivElement>(null);
  const waiting = useAfter(reader.reading);
  const { entries } = transcript;

  const field = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [match, setMatch] = useState<string>();
  const searched = useRef('');
  const searching = !!query.trim();
  const documents = useMemo(() => searching ? entries.map(entryDocument) : [], [entries, searching]);
  const ranked = useRanked(documents, query);
  const count = ranked?.hits.length ?? 0;
  const position = Math.max(0, ranked?.hits.findIndex(index => entries[index]?.id === match) ?? 0);
  const show = (index: number | undefined) => {
    if (index === undefined) return;
    setMatch(entries[index]!.id);
    handle.current?.scrollToIndex(index, 'center');
  };
  // A new search goes to its best match. The same one over turns read again, or shown again, leaves the person where they are.
  useEffect(() => {
    const text = query.trim();
    if (!text) searched.current = '';
    if (!ranked?.hits.length || searched.current === text) return;
    if (ranked.mode !== 'loading') searched.current = text;
    show(ranked.hits[0]);
  }, [ranked, query]);
  useEffect(() => {
    if (!reader.jumpTo) return;
    const index = entries.findIndex(entry => entry.id === reader.jumpTo);
    reader.jumpTo = undefined;
    setQuery('');
    if (index >= 0) handle.current?.scrollToIndex(index, 'center');
  }, [reader, reader.jumpTo, entries]);
  const move = (step: number) => {
    if (!count) return;
    searched.current = query.trim();
    show(ranked!.hits[(position + step + count) % count]);
  };

  // What the keys do to the conversation, and where the focus goes when it is read.
  useEffect(() => {
    c.readerKeys = { top: () => handle.current?.scrollToStart(), end: () => handle.current?.scrollToEnd(), by: (pixels) => box.current?.scrollBy({ top: pixels }) };
    c.focusReaderSearch = () => field.current?.focus();
    c.focusReader = () => box.current?.focus({ preventScroll: true });
    return () => { c.readerKeys = null; c.focusReaderSearch = () => {}; c.focusReader = () => {}; };
  }, [c]);

  const hidden = transcript.hidden_turns;
  const turns = s.defaultTurns > 0 ? `Last ${s.defaultTurns} turns` : 'Last turns';

  return (
    <Column fill>
      <Cluster gap="sm" pad="lg">
        <Cell grow><SearchField ref={field} aria-label="Search loaded turns" placeholder="Search loaded turns"
          title="Search by meaning or keywords. Use double quotes for a phrase. Select All to include older turns."
          value={query} onValueChange={setQuery} onKeyDown={event => {
            if (event.key === 'Enter') { event.preventDefault(); move(event.shiftKey ? -1 : 1); }
            if (event.key === 'Escape' && query) { event.stopPropagation(); setQuery(''); }
          }} /></Cell>
        {searching ? <>
          <Badge variant="secondary" role="status">{count ? (position + 1) + '/' + count : !ranked || ranked.mode === 'loading' ? 'Searching…' : 'No matches'}</Badge>
          <Button variant="ghost" size="icon-sm" aria-label="Previous match" disabled={!count} onClick={() => move(-1)}><Icon name="chevronUp" /></Button>
          <Button variant="ghost" size="icon-sm" aria-label="Next match" disabled={!count} onClick={() => move(1)}><Icon name="chevronDown" /></Button>
        </> : null}
        <ToggleGroup aria-label="How much to show" value={reader.turns === 0 ? 'all' : 'last'} onValueChange={(value) => { if ((value === 'all') !== (reader.turns === 0)) void c.toggleTurns(); }}>
          <ToggleGroupItem value="last">{turns}</ToggleGroupItem>
          <ToggleGroupItem value="all">All</ToggleGroupItem>
        </ToggleGroup>
        {waiting ? <Progress inline size="sm" aria-label="Reading the conversation" value={null} />
          : hidden > 0 ? <Text variant="muted">{plural(hidden, 'earlier turn', 'earlier turns')} not shown</Text> : null}
      </Cluster>
      <VirtualConversation
        label="Conversation"
        ref={handle}
        containerRef={box}
        count={entries.length}
        rowKey={(index) => entries[index]!.id}
        empty={<Empty title="This session has no conversation entries" />}
      >
        {(index) => <Entry entry={entries[index]!} match={index === ranked?.hits[position]} onRaw={() => void c.showRaw(entries[index]!.id)} />}
      </VirtualConversation>
    </Column>
  );
}
