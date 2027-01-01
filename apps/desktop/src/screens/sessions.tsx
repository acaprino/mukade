// The sessions of the installation: Sigrid's `Tree` (only the rows in sight are in the page) with a filter above it, and beside it,
// in a `SplitPane` the person resizes, the selected session (session.tsx). The tree is fed by `tree.ts` (the rows, newest first,
// each under its parent); the model is the controller's. Enter opens the conversation, Space folds a parent, j and k move.
import { useEffect, useLayoutEffect, useMemo, useState, type Ref } from 'react';
import { focusCurrent } from '@acaprino/sigrid';
import type { TreeNode } from '@acaprino/sigrid/assemblies';
import { Tree } from '@acaprino/sigrid/assemblies';
import { Empty, Note, SearchField } from '@acaprino/sigrid/components';
import { Panel, SplitPane } from '@acaprino/sigrid/layout';
import { Badge, Button, Cluster, Column, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Icon, Progress, Text } from '@acaprino/sigrid/primitives';
import { sessionDocument } from '../search/client.ts';
import { useRanked } from '../search/useRanked.ts';
import { currentInstallation } from '../state.ts';
import { arrange, byUpdated, foldedAfter, inFolder, mark, nest, openBranches, search, type Nested } from '../tree.ts';
import { shortTime } from '../time.ts';
import { isHosted } from '../work.ts';
import { useAfter, useController } from './hooks.ts';
import { SessionPane } from './session.tsx';

const SPLIT_KEY = 'mukade.split.sessions';

/** The row of a session: its title, what it is to its parent, and at its end its states and when it was last used. */
function nodeOf(item: Nested, now: Date): TreeNode {
  const { row } = item.place;
  const marker = mark(row);
  const meta = (
    <Cluster gap="xs" wrap={false}>
      {marker && marker.kind !== 'fork' ? <Badge variant="outline">{marker.text}</Badge> : null}
      {row.live ? <Badge tone="success">live</Badge> : null}
      {row.archived ? <Badge variant="secondary">archived</Badge> : null}
      {isHosted(row) ? <Badge variant="secondary" title={row.unreadable}>hosted</Badge> : row.unreadable ? <Badge tone="danger" title={row.unreadable}>unreadable</Badge> : null}
      <Text title={row.updated ?? ''}>{shortTime(row.updated, now)}</Text>
    </Cluster>
  );
  return {
    id: row.id,
    name: row.title ?? `${row.id.slice(0, 8)} (no title)`,
    icon: marker?.kind === 'fork' ? 'branch' : marker ? 'layers' : 'threads',
    meta,
    ...(item.children ? { children: item.children.map((child) => nodeOf(child, now)) } : {}),
  };
}

/** The ids in the order the list shows them: what j and k step through. */
function shownIds(nodes: readonly Nested[], open: ReadonlySet<string>): string[] {
  return nodes.flatMap((node) => [node.place.row.id, ...(node.children && open.has(node.place.row.id) ? shownIds(node.children, open) : [])]);
}

function SessionList({ field, single }: { field: Ref<HTMLInputElement>; single: boolean }) {
  const c = useController();
  const s = c.state;
  const installation = currentInstallation(s);
  const searching = s.query.trim() !== '';
  const { rows, query } = s;
  const documents = useMemo(() => searching ? rows.map(sessionDocument) : [], [searching, rows]);
  const ranked = useRanked(documents, query);
  useEffect(() => {
    if (ranked) c.showSessionHits(rows, query, ranked.hits);
  }, [c, rows, query, ranked]);
  const arranged = useMemo(() => arrange(byUpdated(inFolder(rows, s.folder))), [rows, s.folder]);
  const nested = useMemo(() => nest(query.trim() ? search(arranged, query, s.searchHits) : arranged), [arranged, query, s.searchHits]);
  const nodes = useMemo(() => {
    const now = new Date();
    return nested.map((item) => nodeOf(item, now));
  }, [nested]);
  const open = useMemo(() => (searching ? nested.flatMap(function all(node): string[] { return node.children ? [node.place.row.id, ...node.children.flatMap(all)] : []; }) : openBranches(nested, s.collapsed)), [nested, searching, s.collapsed]);
  const openSet = useMemo(() => new Set(open), [open]);
  const shown = useMemo(() => shownIds(nested, openSet), [nested, openSet]);
  const count = shown.length;
  const folder = s.folder === null ? 'All folders' : s.folder || 'Unknown folder';
  const waiting = useAfter(s.inventoryRead.kind === 'loading' || s.sessionsRead.kind === 'loading');
  // Where the session had the focus, the list takes it back when the person leaves it.
  useEffect(() => {
    // The tree of the sessions is the content of the view: Sigrid puts the focus on its current row.
    c.focusList = () => { focusCurrent(); };
    return () => { c.focusList = () => {}; };
  }, [c]);

  let body;
  if (!installation) {
    if (s.inventoryRead.kind === 'error') body = <Empty fill title="The stores could not be read" description={<Note tone="error" title={s.inventoryRead.message} actions={<Button variant="outline" onClick={() => void c.loadInventory()}>Reload stores</Button>} />} />;
    else if (s.inventoryRead.kind === 'loading') body = waiting ? <Empty fill title="Reading the stores" action={<Progress inline aria-label="Reading the stores" value={null} />} /> : null;
    else body = <Empty fill title="No installations found" description="Scan a folder for portable or custom installations." action={<Button variant="outline" onClick={() => void c.scanFolder()}>Scan folder</Button>} />;
  } else if (installation.error) {
    body = <Empty fill title={installation.label} description={<Note tone="error" title={installation.error} actions={<Button variant="outline" onClick={() => void c.loadInventory()}>Read the stores again</Button>} />} />;
  } else if (s.sessionsRead.kind === 'error') {
    body = <Empty fill title="The sessions could not be read" description={<Note tone="error" title={s.sessionsRead.message} actions={<Button variant="outline" onClick={() => void c.pickInstallation(installation.key, true)}>Retry</Button>} />} />;
  } else if (s.sessionsRead.kind === 'loading' && !rows.length) {
    // Rows that are read again stay, with the focus and the place in them.
    body = waiting ? <Empty fill title="Reading the sessions" action={<Progress inline aria-label="Reading the sessions" value={null} />} /> : null;
  } else if (!nodes.length && searching && rows.length && (!ranked || ranked.mode === 'loading')) {
    body = <Empty fill title="Searching sessions…" />;
  } else if (!nodes.length) {
    body = <Empty fill title={searching ? `No session matches “${s.query.trim()}”` : `${installation.label} has no sessions${s.folder !== null ? ' in this folder' : ''}`} />;
  } else {
    body = (
      <Tree
        aria-label="Sessions"
        fill
        virtual
        followFocus
        typeahead={false}
        nodes={nodes}
        selected={s.selected}
        onSelect={(id) => c.pickSession(id)}
        onOpen={(id) => { c.pickSession(id); c.openSession(); }}
        expanded={open}
        onExpandedChange={(next) => { if (!searching && !(single && s.sessionOpen)) c.setCollapsed(foldedAfter(nested, next, s.collapsed)); }}
        onKeyDown={(event, id) => {
          if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
          const step = event.key === 'j' ? 1 : event.key === 'k' ? -1 : 0;
          if (step === 0) return;
          event.preventDefault();
          const next = shown[Math.max(0, Math.min(shown.length - 1, shown.indexOf(id) + step))];
          if (next !== undefined) c.pickSession(next);
        }}
      />
    );
  }

  return (
    <Panel
      title="Sessions"
      subtitle={<>{folder} · {searching ? `${count} shown` : count}</>}
      actions={(
        <Cluster gap="xs" wrap={false}>
          <Button variant="ghost" size="icon-sm" aria-label="Reload" title="Read every store again (R)" onClick={() => void c.reload()}><Icon name="refresh" /></Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon-sm" aria-label="Add sessions" title="Add sessions"><Icon name="plus" /></Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => c.open({ kind: 'quick-launch' })}><Icon name="play" />Quick launch…</DropdownMenuItem>
              <DropdownMenuItem title="Look for portable or custom installations in a folder" onSelect={() => void c.scanFolder()}><Icon name="folder" />Scan folder…</DropdownMenuItem>
              <DropdownMenuItem title="Write a dump document into an installation" onSelect={() => c.importDocument()}><Icon name="upload" />Import document…</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </Cluster>
      )}
      tools={(
        <SearchField
          ref={field}
          aria-label="Filter sessions"
          placeholder="Topic, title, ID or folder"
          title="Search by meaning or keywords. Use double quotes for a phrase."
          value={s.query}
          onValueChange={(value) => c.setQuery(value)}
          onKeyDown={(event) => { if (event.key === 'Enter') { event.preventDefault(); focusCurrent(); } }}
        />
      )}
    >
      {/* Where the list and the session take turns, a press on a row opens it and folds nothing; the arrows go on moving
          down the list, and Left and Right fold. */}
      <Column fill onClickCapture={(event) => { if (single && event.target instanceof Element && event.target.closest('[role=treeitem]')) c.setSessionOpen(true); }}>
        {body}
      </Column>
    </Panel>
  );
}

/** The sessions view: the list, and beside it the session chosen where there is room (one at a time where there is not). */
export function SessionsScreen({ field }: { field: Ref<HTMLInputElement> }) {
  const c = useController();
  const [panes, setPanes] = useState<1 | 2>(2);
  const single = panes === 1;
  useLayoutEffect(() => { c.singlePane = single; }, [c, single]);
  return (
    <SplitPane
      start={<SessionList field={field} single={single} />}
      startLabel="Sessions of the installation"
      endLabel="Session"
      label="Resize the sessions list"
      storageKey={SPLIT_KEY}
      defaultSize={420}
      minStart={280}
      minEnd={400}
      show={c.state.sessionOpen ? 'end' : 'start'}
      onPanesChange={setPanes}
    >
      <SessionPane single={single} />
    </SplitPane>
  );
}
