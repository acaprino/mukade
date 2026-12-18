// The transcript reader (spec F5, §4.3): Sigrid's `VirtualConversation`, of which only the entries in sight are in the page (a session can
// hold 10,000 of them), one `Message` per native entry with its reasoning, tool calls and results behind rows of their own. Tabs:
// Conversation, and Raw (the native records of one entry, pretty JSON). A transcript opens at its end, where the conversation is now;
// a live session read again keeps the place.
import { useEffect, useMemo, useRef, useState } from 'react';
import { VirtualConversation, type VirtualConversationHandle } from '@acaprino/sigrid/virtual';
import { Empty, MarkdownBlocks, Message, Note, Reasoning, SearchField, ToolCall } from '@acaprino/sigrid/components';
import { Panel } from '@acaprino/sigrid/layout';
import { Badge, Button, Cluster, Column, Icon, Progress, ScrollArea, Select, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { entryDocument } from '../search/client.ts';
import { useRanked } from '../search/useRanked.ts';
import { clockTime } from '../time.ts';
import type { Block, EntryView } from '../types.ts';
import { Ask } from './ask.tsx';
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

function Raw() {
  const c = useController();
  const reader = c.state.reader!;
  const entries = reader.transcript?.entries ?? [];
  const first = entries[0]?.id;
  // Raw opened from the tab, not from an entry: it starts on the first.
  useEffect(() => { if (!reader.rawEntry && first) void c.showRaw(first); }, [c, reader.rawEntry, first]);
  const options = entries.map((entry) => ({ value: entry.id, label: `${leadRole(entry)} · ${entry.blocks[0]?.text.replace(/\s+/g, ' ').slice(0, 70) ?? ''}` }));
  const records = reader.raw;
  return (
    <Column gap="md" pad="md" fill>
      <Select aria-label="Native records of" options={options} value={reader.rawEntry ?? first ?? ''} onValueChange={(id) => void c.showRaw(id)} />
      {records === null
        ? <Progress aria-label="Reading the records" value={null} />
        : <ScrollArea aria-label="Native records"><Text as="div" pre mono>{JSON.stringify(records.length === 1 ? records[0] : records, null, 2)}</Text></ScrollArea>}
    </Column>
  );
}

export function Reader({ single }: { single: boolean }) {
  const c = useController();
  const s = c.state;
  const reader = s.reader;
  const handle = useRef<VirtualConversationHandle>(null);
  const box = useRef<HTMLDivElement>(null);
  const waiting = useAfter(reader !== null && reader.transcript === null && reader.error === null);
  const transcript = reader?.transcript ?? null;
  const entries = useMemo(() => transcript?.entries ?? [], [transcript]);
  const tab = reader?.tab ?? 'conversation';

  const field = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [position, setPosition] = useState(0);
  const searching = tab === 'conversation' && !!query.trim();
  const documents = useMemo(() => searching ? entries.map(entryDocument) : [], [entries, searching]);
  const ranked = useRanked(documents, query);
  const count = ranked?.hits.length ?? 0;
  useEffect(() => { setQuery(''); }, [reader?.id, reader?.key]);
  useEffect(() => { setPosition(0); }, [ranked]);
  useEffect(() => {
    const index = ranked?.hits[position];
    if (index !== undefined) handle.current?.scrollToIndex(index, 'center');
  }, [ranked, position]);
  useEffect(() => {
    if (!reader?.jumpTo || tab !== 'conversation') return;
    const index = entries.findIndex(entry => entry.id === reader.jumpTo);
    reader.jumpTo = undefined;
    setQuery('');
    if (index >= 0) handle.current?.scrollToIndex(index, 'center');
  }, [reader, reader?.jumpTo, entries, tab]);
  const move = (step: number) => {
    if (count) setPosition(i => (i + step + count) % count);
  };

  // What the keys do to the conversation, and where the focus goes when it is read.
  useEffect(() => {
    c.readerKeys = { top: () => handle.current?.scrollToStart(), end: () => handle.current?.scrollToEnd(), by: (pixels) => box.current?.scrollBy({ top: pixels }) };
    c.focusReaderSearch = () => field.current?.focus();
    c.focusReader = () => box.current?.focus({ preventScroll: true });
    return () => { c.readerKeys = null; c.focusReaderSearch = () => {}; c.focusReader = () => {}; };
  }, [c, tab, reader === null]);

  if (reader === null) {
    return <Empty fill title="No transcript open" description="Select a session and press Enter to read it." />;
  }
  const row = s.rows.find((one) => one.id === reader.id);
  const title = transcript?.title ?? row?.title ?? reader.id;
  const hidden = transcript?.hidden_turns ?? 0;
  const turns = s.defaultTurns > 0 ? `Last ${s.defaultTurns} turns` : 'Last turns';

  let body;
  if (reader.error !== null) {
    body = <Empty fill title="The transcript could not be read" description={<Note tone="error" title={reader.error} actions={<Button variant="outline" onClick={() => void c.openReader(reader.turns)}>Read transcript again</Button>} />} />;
  } else if (transcript === null) {
    body = waiting ? <Empty fill title="Reading the transcript" action={<Progress inline aria-label="Reading the transcript" value={null} />} /> : null;
  } else if (tab === 'ask') {
    body = <Ask thread={reader.questions} transcript={transcript} />;
  } else if (tab === 'raw') {
    body = <Raw />;
  } else {
    body = (
      <Column fill>
        <Cluster gap="sm" pad="sm" wrap={false}>
          <SearchField ref={field} aria-label="Search loaded turns" placeholder="Search loaded turns"
            title="Search by meaning or keywords. Use double quotes for a phrase. Select All to include older turns."
            value={query} onValueChange={setQuery} onKeyDown={event => {
              if (event.key === 'Enter') { event.preventDefault(); move(event.shiftKey ? -1 : 1); }
              if (event.key === 'Escape' && query) { event.stopPropagation(); setQuery(''); }
            }} />
          {searching ? <>
            <Badge variant="secondary" role="status">{count ? (position + 1) + '/' + count : !ranked || ranked.mode === 'loading' ? 'Searching…' : 'No matches'}</Badge>
            <Button variant="ghost" size="icon-sm" aria-label="Previous match" disabled={!count} onClick={() => move(-1)}><Icon name="chevronUp" /></Button>
            <Button variant="ghost" size="icon-sm" aria-label="Next match" disabled={!count} onClick={() => move(1)}><Icon name="chevronDown" /></Button>
          </> : null}
        </Cluster>
        <VirtualConversation
          label="Transcript"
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

  return (
    <Panel
      title={title}
      level={3}
      subtitle={row?.id.slice(0, 8)}
      actions={<Button variant="ghost" size="icon-sm" aria-label="Close the transcript" title="Close the transcript" onClick={() => c.closeReader(true)}><Icon name="close" /></Button>}
      tools={(
        <Cluster gap="sm">
          {single ? <Button variant="outline" size="sm" onClick={() => c.closeReader(true)}><Icon name="back" />Sessions</Button> : null}
          <ToggleGroup aria-label="Reader tab" value={tab} onValueChange={(value) => c.setTab(value as typeof tab)}>
            <ToggleGroupItem value="conversation">Conversation</ToggleGroupItem>
            <ToggleGroupItem value="raw">Raw</ToggleGroupItem>
            <ToggleGroupItem value="ask">Ask</ToggleGroupItem>
          </ToggleGroup>
          {tab !== 'ask' ? <ToggleGroup aria-label="How much to show" value={reader.turns === 0 ? 'all' : 'last'} onValueChange={(value) => { if ((value === 'all') !== (reader.turns === 0)) void c.toggleTurns(); }}>
            <ToggleGroupItem value="last">{turns}</ToggleGroupItem>
            <ToggleGroupItem value="all">All</ToggleGroupItem>
          </ToggleGroup> : null}
          {hidden > 0 && tab === 'conversation' ? <Text variant="muted">{hidden} earlier turn{hidden === 1 ? '' : 's'} not shown</Text> : null}
        </Cluster>
      )}
    >
      {body}
    </Panel>
  );
}
