// The selected session, in one pane beside the list: its name and what can be done with it at the top, always at the same place, and
// under them its tabs. Overview has its facts and its work on disk (detail.tsx); Conversation, Raw and Ask are about what was said in
// it (reader.tsx, ask.tsx) and read it the first time one of them is chosen. Where the list and the session take turns, a button leads
// back to the list.
import { useEffect, useRef } from 'react';
import { Empty } from '@acaprino/sigrid/components';
import { Panel, Places } from '@acaprino/sigrid/layout';
import { Button, Cell, Cluster, Column, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Heading, Icon, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import type { Controller } from '../controller.ts';
import { currentInstallation, selectedRow, shownTab, type SessionTab } from '../state.ts';
import { shortTime } from '../time.ts';
import type { SessionRow } from '../types.ts';
import { canStartIn, isHosted } from '../work.ts';
import { SessionOverview } from './detail.tsx';
import { useController } from './hooks.ts';
import { Ask } from './ask.tsx';
import { Conversation, Raw, Read } from './reader.tsx';

const TABS: readonly [SessionTab, string][] = [['overview', 'Overview'], ['conversation', 'Conversation'], ['raw', 'Raw'], ['ask', 'Ask']];

/** What can be done with the session. One solid button: Hop, or Start in… where the conversation cannot be read and its folder can still be used.
 *  In Ask the solid one is Send (`solid` false). */
function SessionActions({ c, row, installation, solid }: { c: Controller; row: SessionRow; installation: string; solid: boolean }) {
  const unreadable = Boolean(row.unreadable);
  return (
    <Cluster gap="sm" wrap={false}>
      <Button size="sm" variant="outline" disabled={unreadable} title="Continue the session in a terminal (Shift+R)" onClick={() => void c.resume(installation, row.id)}><Icon name="play" />Resume</Button>
      {canStartIn(row)
        ? <Button size="sm" title="Start another harness in this folder, with a note on what was done (S)" onClick={() => c.startIn(row)}><Icon name="play" />Start in…</Button>
        : <Button size="sm" variant={solid ? 'default' : 'outline'} disabled={unreadable} title="Copy the session into another installation (H)" onClick={() => c.startHop()}><Icon name="importExport" />Hop…</Button>}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon-sm" aria-label="More about the session" title="More about the session" disabled={unreadable && !row.cwd}><Icon name="more" /></Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {row.cwd ? <DropdownMenuItem title="Launch a harness here (Shift+S)" onSelect={() => c.open({ kind: 'quick-launch', cwd: row.cwd })}><Icon name="play" />Launch in this folder…</DropdownMenuItem> : null}
          <DropdownMenuItem disabled={unreadable} onSelect={() => void c.exportSelected(false)}><Icon name="download" />Export</DropdownMenuItem>
          <DropdownMenuItem disabled={unreadable} onSelect={() => void c.exportSelected(true)}><Icon name="save" />Export as…</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </Cluster>
  );
}

export function SessionPane({ single }: { single: boolean }) {
  const c = useController();
  const s = c.state;
  const row = selectedRow(s);
  const installation = currentInstallation(s);
  const back = useRef<HTMLButtonElement>(null);
  const alone = single && s.sessionOpen;
  // The list went away with the row that had the focus: the way back to it takes the focus.
  useEffect(() => {
    const active = document.activeElement;
    if (alone && (active === null || active === document.body || !active.checkVisibility())) back.current?.focus({ preventScroll: true });
  }, [alone]);
  if (!row || !installation) return <Empty fill title="No session selected" description="Pick a session in the list to see what it did and carry it on." />;
  const tab = shownTab(s);
  const key = `${installation.key}/${row.id}`;
  const title = row.title ?? `${row.id.slice(0, 8)} (no title)`;
  // The head has the same height for every session, so that its buttons and tabs stay where they are while the person moves down the
  // list: a long title is cut, and whole in the overview.
  return (
    <Panel
      title={title}
      hideHeader
      tools={(
        <Cell grow>
          <Column gap="sm">
            <Cluster gap="sm" wrap={false}>
              <Cell grow>
                <Heading level={3} size="small" truncate>{title}</Heading>
                <Text as="p" variant="muted" truncate>
                  {row.live ? <><Text tone="success">live</Text> · </> : null}
                  {isHosted(row) ? 'hosted · ' : row.unreadable ? <><Text tone="danger">unreadable</Text> · </> : null}
                  {installation.label}{row.updated ? ` · ${shortTime(row.updated)}` : ''}
                </Text>
              </Cell>
              <SessionActions c={c} row={row} installation={installation.key} solid={tab !== 'ask'} />
            </Cluster>
            <Cluster gap="sm">
              {single ? <Button ref={back} variant="outline" size="sm" onClick={() => c.setSessionOpen(false)}><Icon name="back" />Sessions</Button> : null}
              <ToggleGroup aria-label="What to show of the session" value={tab} onValueChange={(value) => c.setTab(value as SessionTab)}>
                {TABS.map(([id, label]) => <ToggleGroupItem key={id} value={id} disabled={id !== 'overview' && Boolean(row.unreadable)}>{label}</ToggleGroupItem>)}
              </ToggleGroup>
            </Cluster>
          </Column>
        </Cell>
      )}
    >
      {/* The conversation keeps its place and its search while another tab is shown. */}
      <Places<SessionTab>
        current={tab}
        prepare={false}
        screens={{
          overview: <SessionOverview installation={installation} row={row} />,
          conversation: <Read key={key}>{(transcript) => <Conversation transcript={transcript} />}</Read>,
          raw: <Read key={key}>{() => <Raw />}</Read>,
          ask: <Read key={key}>{(transcript) => <Ask thread={c.state.reader!.questions} transcript={transcript} />}</Read>,
        }}
      />
    </Panel>
  );
}
