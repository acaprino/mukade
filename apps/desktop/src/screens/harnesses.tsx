import { OperationHistory } from './maintenance.tsx';
// Its sections are in the sidebar (sidebar.tsx). All copies, Needs attention and Portable are one sortable table, or a list on a narrow
// window. By harness keeps the standard store and every copy of the program the
// finder (`vago`) knows on this computer, system and portable, each opening its details in the inspector, the one Mukade runs marked;
// then the other installations found for it (custom stores); a card for the copies of a harness with no card of its own; a filter
// over them all; a scan of the whole computer, one folder at a time. The copies are drawn
// even when Mukade's own command line cannot say which binaries it runs: the finder is a program of its own.
import { DataTable, type DataColumn } from '@acaprino/sigrid/table';
import { VirtualList } from '@acaprino/sigrid/virtual';
import { useMedia } from '@acaprino/sigrid';
import { useEffect, useRef } from 'react';
import { Disclosure, Empty, DescriptionList, ItemList, ItemRow, Note, SearchField, type ItemFact } from '@acaprino/sigrid/components';
import { Panel } from '@acaprino/sigrid/layout';
import {
  Badge, Button, Card, Cell, Cluster, Column, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Grid, Heading, Icon, Progress, Section, Split, Text, type BadgeTone,
} from '@acaprino/sigrid/primitives';
import type { Controller } from '../controller.ts';
import {
  formatSize, hasUpdateAvailable, isInstalled, isRunBy, matchesFilter, needsAttention, updateOf, type CopyGroup, type InstallationRecord,
} from '../finder.ts';
import type { FinderController } from '../findercontroller.ts';
import { plural } from '../tree.ts';
import type { HarnessView, Installation } from '../types.ts';
import { useController, useStore } from './hooks.ts';
import { HarnessMark } from './mark.tsx';
import { HARNESS_SECTIONS } from './sidebar.tsx';

const STATUS_TEXT: Record<HarnessView['status'], string> = {
  installed: 'installed', configured: 'configured', unusable: 'no such file', missing: 'not found',
};

/** The installations of a harness besides the standard one: the ones a scan found (including Vago portable copies). */
function More({ c, others }: { c: Controller; others: Installation[] }) {
  return (
    <Section title={`More installations · ${others.length}`} level={4} icon={<Icon name="layers" />}>
      <ItemList aria-label="More installations">
        {others.map((item) => (
          <ItemRow
            key={item.key}
            title={item.label}
            description={item.engine ? `${item.store ?? ''} · engine ${item.engine}` : item.store}
            meta={item.error ? 'error' : plural(item.count, 'session', 'sessions')}
            disabled={item.count === 0}
            onClick={() => { c.chooseView('sessions'); void c.pickInstallation(item.key); }}
          />
        ))}
      </ItemList>
    </Section>
  );
}

function copyBadge(record: InstallationRecord): { label: string; tone?: BadgeTone } {
  switch (record.status) {
    case 'ok': return { label: record.active ? 'Active' : 'Installed', tone: 'success' };
    case 'running': return { label: 'Running', tone: 'spot' };
    case 'shadowed': return { label: 'Shadowed', tone: 'warning' };
    case 'broken': return { label: 'Broken', tone: 'danger' };
    case 'missing': return { label: 'Missing', tone: 'danger' };
    case 'not_found': return { label: 'Home only' };
    default: return { label: record.status };
  }
}

function copyTitle(record: InstallationRecord): string {
  if (record.bundled) return 'Bundled copy (VS Code)';
  if (record.kind === 'portable') return record.name;
  if (record.status === 'not_found') return 'Home folder (program not found)';
  return record.method === 'unknown' ? 'System copy (method unknown)' : `System copy (${record.method})`;
}

function copyFacts(record: InstallationRecord, harness: HarnessView | undefined): ItemFact[] {
  const facts: ItemFact[] = record.status === 'not_found'
    ? []
    : [record.version ? { text: `v${record.version}`, numeric: true, tone: 'strong' } : { text: 'Version unknown' }];
  if (hasUpdateAvailable(record) && record.latest_version) facts.push({ text: `latest ${record.latest_version}`, numeric: true, tone: 'accent' });
  if (harness && isRunBy(record, harness)) facts.push({ text: 'Mukade runs this', tone: 'accent' });
  if (record.origin === 'mukade_sandbox') facts.push({ text: 'Mukade sandbox' });
  else if (record.kind === 'portable') facts.push({ text: 'Portable' });
  else if (record.bundled) facts.push({ text: 'Unmanaged' });
  if (record.marker_error) facts.push({ text: 'Broken marker', tone: 'strong' });
  else if (record.moved) facts.push({ text: 'Moved folder', tone: 'strong' });
  else if (record.interrupted_operation) facts.push({ text: 'Interrupted lock', tone: 'strong' });
  else if (record.home.conflicts.length > 0) facts.push({ text: 'Home conflict', tone: 'strong' });
  return facts;
}

/** Every copy of the harness's program the finder knows: a row opens its details in the inspector. */
function Copies({ finder, copies, harness }: { finder: FinderController; copies: InstallationRecord[]; harness?: HarnessView }) {
  return (
    <Section title={`Copies on this computer · ${copies.length}`} level={4} icon={<Icon name="package" />}>
      <ItemList aria-label="Copies on this computer">
        {copies.map((record) => {
          const badge = copyBadge(record);
          return (
            <ItemRow
              key={record.target}
              title={copyTitle(record)}
              description={record.executable?.path ?? record.folder ?? record.home.path ?? undefined}
              facts={copyFacts(record, harness)}
              meta={record.home.exists ? formatSize(record.home.size_bytes, record.home.size_approximate) : undefined}
              end={badge.tone ? <Badge tone={badge.tone}>{badge.label}</Badge> : <Badge variant="secondary">{badge.label}</Badge>}
              current={finder.detailsOpen && finder.selected === record.target}
              onClick={() => finder.select(record.target)}
            />
          );
        })}
      </ItemList>
    </Section>
  );
}

/** Why the last check could not read a harness's feed: said in words, what the feed answered kept behind a disclosure. */
function FeedError({ finder, error }: { finder: FinderController; error: string }) {
  const at = finder.checkedAt?.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  return (
    <Column gap="xs">
      <Text variant="muted">Updates not checked{at ? ` at ${at}` : ''}: the release feed could not be reached.</Text>
      <Disclosure label="What the feed answered"><Text mono variant="muted">{error}</Text></Disclosure>
    </Column>
  );
}

/** A harness's own card. `copies` are those the filter keeps. */
function HarnessCard({ c, harness, copies }: { c: Controller; harness: HarnessView; copies: InstallationRecord[] }) {
  const installations = c.state.installations;
  const standard = installations.find((item) => item.key === harness.id);
  const others = installations.filter((item) => item.harness === harness.id && item.scanned);
  const all = c.finder.copiesOf(harness.id);
  const installed = all.filter(isInstalled).length;
  // The update is the binary Mukade runs, against the latest version the last check read for the harness.
  const update = updateOf(harness.version, c.finder.records.filter((record) => record.harness === harness.id));
  const missing = c.finder.records.find(row => row.harness === harness.id && row.status === 'not_found');
  const feedError = c.finder.updateErrors[harness.id];
  const elsewhere = harness.status === 'missing' && installed > 0;
  const binary = harness.binary
    ? (harness.status === 'unusable' ? <>{harness.binary}<Text tone="danger"> · no such file: Mukade cannot run it</Text></> : harness.binary)
    : elsewhere
      ? `not on PATH and not at its usual place: Mukade runs none of the copies below; name one with ${harness.binary_env}`
      : `not on PATH and not at its usual place; name one with ${harness.binary_env}`;
  return (
    <Card as="section" aria-label={harness.display}>
      <Cluster gap="sm">
        <HarnessMark harness={harness.id} size="md" />
        <Heading size="card" level={3}>{harness.display}</Heading>
        {elsewhere
          ? <Badge tone="warning">not on PATH</Badge>
          : <Badge tone={harness.status === 'missing' || harness.status === 'unusable' ? 'danger' : 'success'}>{STATUS_TEXT[harness.status]}</Badge>}
        {harness.version ? <Text mono variant="muted">{harness.version}</Text> : null}
        {update ? <Badge tone="spot">Update {update}</Badge> : null}
        {all.some(needsAttention) ? <Badge tone="warning">Attention</Badge> : null}
      </Cluster>
      <DescriptionList
        aria-label={`${harness.display}: binary and store`}
        items={[
          { name: 'Binary', value: binary, code: Boolean(harness.binary) },
          harness.binary ? { name: 'Found by', value: harness.source } : null,
          { name: 'Store', value: <>{harness.store ?? 'none known'}{harness.store && !harness.store_exists ? <Text variant="muted"> · not there yet</Text> : null}</>, code: Boolean(harness.store) },
          { name: 'Sessions', value: standard?.error ? <Text tone="danger">{standard.error}</Text> : String(standard?.count ?? 0) },
          { name: 'Writes', value: harness.destination ? 'yes: a hop or an import can land here' : 'no: read only' },
        ]}
      />
      {missing ? <Cluster><Button variant="outline" size="sm" onClick={() => c.finder.select(missing.target)}>
        <Icon name="download" />{missing.interrupted_operation ? 'Recover' : 'Install'} {harness.display}…
      </Button></Cluster> : null}
      {standard && standard.count > 0 ? (
        <Cluster><Button variant="outline" size="sm" onClick={() => { c.chooseView('sessions'); void c.pickInstallation(standard.key); }}><Icon name="history" />Show sessions</Button></Cluster>
      ) : null}
      {copies.length ? <Copies finder={c.finder} copies={copies} harness={harness} /> : null}
      {feedError ? <FeedError finder={c.finder} error={feedError} /> : null}
      {others.length ? <More c={c} others={others} /> : null}
    </Card>
  );
}

/** The copies of a harness that has no card of its own: one Mukade does not know, a copy whose marker names none, or every harness
 *  while Mukade's own list is not there. */
function CopiesCard({ finder, group }: { finder: FinderController; group: CopyGroup }) {
  const feedError = finder.updateErrors[group.harness];
  return (
    <Card as="section" aria-label={group.display}>
      <Cluster gap="sm">
        <HarnessMark harness={group.harness} size="md" />
        <Heading size="card" level={3}>{group.display}</Heading>
        {group.records.some(needsAttention) ? <Badge tone="warning">Attention</Badge> : null}
      </Cluster>
      <Copies finder={finder} copies={group.records} />
      {feedError ? <FeedError finder={finder} error={feedError} /> : null}
    </Card>
  );
}

/** Whether the filter names the harness itself (then all its copies stay). */
function namesHarness(harness: HarnessView, query: string): boolean {
  const words = query.trim().toLowerCase();
  return !words || [harness.display, harness.id, harness.binary, harness.store].some((field) => field?.toLowerCase().includes(words));
}

/** The same target opens the same inspector from an inventory row or from its overview card. */
function InstallationTable({ records, finder, inventory }: {
  records: InstallationRecord[]; finder: FinderController; inventory: HarnessView[] | null;
}) {
  const narrow = useMedia('(width < 800px)');
  const used = (record: InstallationRecord) => {
    const harness = inventory?.find(item => item.id === record.harness);
    return harness && isRunBy(record, harness);
  };
  const badge = (record: InstallationRecord) => {
    const status = copyBadge(record);
    return status.tone ? <Badge tone={status.tone}>{status.label}</Badge> : <Badge variant="secondary">{status.label}</Badge>;
  };
  const columns: DataColumn<InstallationRecord>[] = [
    { id: 'harness', header: 'Harness', sortValue: r => r.display, cell: r => (
      <Cluster gap="sm" wrap={false}><HarnessMark harness={r.harness} /><Text variant="strong">{r.display}</Text></Cluster>
    ) },
    { id: 'copy', header: 'Copy', sortValue: copyTitle, cell: copyTitle },
    { id: 'version', header: 'Version', sortValue: r => r.version, cell: r => (
      <Cluster gap="xs"><Text mono>{r.version ?? '—'}</Text>
        {hasUpdateAvailable(r) ? <Badge tone="info">Update {r.latest_version}</Badge> : null}
      </Cluster>
    ) },
    { id: 'status', header: 'Status', sortValue: r => r.status, cell: badge },
    { id: 'used', header: 'Used by Mukade', sortValue: r => used(r) ? 1 : 0, cell: r => used(r) ?
      <Cluster gap="xs"><Icon name="check" /><Text>Yes</Text></Cluster> : '—' },
    { id: 'size', header: 'Home size', align: 'end', sortValue: r => r.home.size_bytes,
      cell: r => r.home.exists ? formatSize(r.home.size_bytes, r.home.size_approximate) : '—' },
  ];
  if (!records.length) return <Empty fill title={finder.status === 'loading' ? 'Looking for copies…' : 'No copies match'}
    description="Change the filter, or open By harness to see every harness." />;
  if (narrow) return (
    <VirtualList fill variable aria-label="Installed copies" count={records.length} rowKey={i => records[i].target} pad="md">
      {i => {
        const r = records[i];
        return <ItemRow title={r.display} wrapDescription description={[copyTitle(r), r.version, used(r) ? 'Used by Mukade' : '', hasUpdateAvailable(r) ? 'Update available' : ''].filter(Boolean).join(' · ')}
          leading={<HarnessMark harness={r.harness} />} end={badge(r)} current={finder.selected === r.target} onClick={() => finder.select(r.target)} />;
      }}
    </VirtualList>
  );
  return <DataTable columns={columns} rows={records} aria-label="Installed copies" rowId={r => r.target}
    current={finder.selected ?? undefined} onRowPress={r => finder.select(r.target)} fill />;
}

export function HarnessesScreen() {
  const c = useController();
  const h = c.harnesses;
  const finder = c.finder;
  useStore(h);
  useStore(finder);
  const filter = useRef<HTMLInputElement>(null);
  const section = c.state.harnessSection;
  const table = section !== 'overview';
  // Ctrl+F on this page comes here: the shell's search of the view.
  useEffect(() => {
    c.focusHarnessFilter = () => filter.current?.focus();
    return () => { c.focusHarnessFilter = () => {}; };
  }, [c]);
  const found = c.state.installations.filter((item) => item.scanned).length;
  const scan = h.scan;
  const folders = c.state.scan;
  const query = finder.query;
  const keep = (records: InstallationRecord[]) => records.filter((record) => matchesFilter(record, query));
  // Without Mukade's list (its command line is not there, or the binaries could not be checked) the finder's copies still are.
  const problem = c.state.commandLine
    ? (
      <Note
        tone="error"
        title="Mukade's command line is not available"
        actions={<Button variant="outline" onAction={() => c.retryCommandLine()}><Icon name="refresh" />Retry</Button>}
      >
        {c.state.commandLine}
      </Note>
    )
    : h.error
      ? <Note tone="error" title="The harnesses could not be checked" actions={<Button variant="outline" onClick={() => void h.refresh()}>Check again</Button>}>{h.error}</Note>
      : null;
  const inventory = problem ? null : h.inventory;
  const cards = inventory?.flatMap((harness) => {
    const copies = c.finder.copiesOf(harness.id);
    if (namesHarness(harness, query)) return [<HarnessCard key={harness.id} c={c} harness={harness} copies={copies} />];
    const kept = keep(copies);
    return kept.length ? [<HarnessCard key={harness.id} c={c} harness={harness} copies={kept} />] : [];
  }) ?? [];
  const groups = finder.groupsOutside(new Set(inventory?.map((harness) => harness.id) ?? []))
    .map((group) => ({ ...group, records: keep(group.records) }))
    .filter((group) => group.records.length > 0);
  const filtered = finder.records.filter(record => matchesFilter(record, query) &&
    (section === 'attention' ? needsAttention(record) : section !== 'portable' || record.kind === 'portable'));
  const nothing = cards.length === 0 && groups.length === 0;
  let body;
  if (!problem && !inventory) {
    body = <Empty fill title="Looking for the harnesses" action={<Progress inline aria-label="Looking for the harnesses" value={null} />} />;
  } else {
    body = (
      <Column gap="lg" pad="lg">
        {problem}
        {finder.status === 'error' ? (
          <Note
            tone="error"
            title="The harness finder (vago) could not list the copies on this computer"
            actions={<Button variant="outline" onAction={() => finder.refresh()}><Icon name="refresh" />Retry</Button>}
          >
            {finder.error}
          </Note>
        ) : null}
        {finder.warnings.length ? <Note tone="warning" announce={false} title="The finder left something out" items={[...finder.warnings]} /> : null}
        {nothing && query.trim() ? (
          <Empty
            title="No harness matches"
            description={`Nothing here holds «${query.trim()}».`}
            action={<Button variant="outline" onClick={() => finder.setQuery('')}>Show all harnesses</Button>}
          />
        ) : (
          <Grid min="lg" gap="lg">
            {cards}
            {groups.map((group) => <CopiesCard key={group.harness} finder={finder} group={group} />)}
          </Grid>
        )}
        <Section title={`Folders and stores scanned · ${folders.length}`} level={3} icon={<Icon name="folder" />}>
          {folders.length ? (
            <Column gap="xs">
              {folders.map((dir) => (
                <Split key={dir}>
                  <Text mono truncate>{dir}</Text>
                  <Button variant="ghost" size="sm" title="Stop listing what this folder holds" onClick={() => void h.forgetFolder(dir)}>Forget folder</Button>
                </Split>
              ))}
            </Column>
          ) : <Text variant="muted">Scan this computer, or one folder, to find portable and custom installations.</Text>}
        </Section>
      </Column>
    );
  }
  // Found: a binary Mukade runs, or a copy the finder knows that runs.
  const present = inventory?.filter((one) => one.status === 'installed' || one.status === 'configured' || finder.copiesOf(one.id).some(isInstalled)).length;
  const none = table && !finder.records.length && finder.status === 'ready';
  return (
    <Panel
      title={HARNESS_SECTIONS.find((one) => one.id === section)!.label}
      subtitle={table ? plural(filtered.length, 'copy', 'copies') : inventory ? `${present} of ${inventory.length} found · ${found} more installation${found === 1 ? '' : 's'}${finder.status === 'loading' && finder.records.length === 0 ? ' · reading the copies…' : ''}` : h.reading ? 'looking…' : undefined}
      actions={(
        <Cluster gap="sm">
          <OperationHistory />
          <Button variant="outline" size="sm" title="Launch a harness in a folder (Ctrl+Shift+N)" onClick={() => c.open({ kind: 'quick-launch' })}><Icon name="play" />Quick launch…</Button>
          <Button variant="ghost" size="icon-sm" aria-label="Check again" title="Look at the harnesses and their copies again (R)" disabled={h.reading} onClick={() => { void h.refresh(); void finder.refresh(); }}><Icon name="refresh" /></Button>
          <Button
            variant="outline"
            size="sm"
            title="Ask each harness's release feed for its latest version (U)"
            disabled={finder.status === 'loading' && !finder.checkingUpdates}
            loading={finder.checkingUpdates}
            loadingText="Checking…"
            onAction={() => finder.refresh(true)}
          >
            <Icon name="download" />Check for updates
          </Button>
          {scan
            ? <Button variant="outline" size="sm" onClick={() => h.stopScan()}><Icon name="stop" />Stop the scan</Button>
            : (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button variant="outline" size="sm" title="Look for copies Mukade does not list yet"><Icon name="search" />Scan<Icon name="chevronDown" /></Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuItem disabled={Boolean(c.state.commandLine)} title="Look in your home and in every folder of every drive" onSelect={() => void h.scanComputer()}><Icon name="device" />This computer</DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => void c.scanFolder()}><Icon name="folder" />A folder…</DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            )}
        </Cluster>
      )}
      tools={(
        <Cell grow>
          <Column gap="sm">
            <SearchField
              ref={filter}
              aria-label="Filter the harnesses and their copies"
              placeholder="Filter by harness, method or path"
              value={query}
              onValueChange={(value) => finder.setQuery(value)}
            />
            {table ? problem : null}
            {table && finder.status === 'error' ? (
              <Note tone="error" title="Could not list installed copies" actions={<Button variant="outline" onAction={() => finder.refresh()}>Retry</Button>}>{finder.error}</Note>
            ) : null}
            {table && finder.warnings.length ? <Note tone="warning" title="The finder left something out" items={[...finder.warnings]} /> : null}
            {scan ? (
              <Cluster gap="sm">
                <Text truncate>Scanning {scan.root} · {scan.done} of {scan.total} folders · {scan.found} found</Text>
                <Progress inline size="sm" aria-label="System scan" value={scan.total ? Math.round((scan.done / scan.total) * 100) : null} showValue />
              </Cluster>
            ) : null}
          </Column>
        </Cell>
      )}
    >
      {none ? (
        <Empty fill title="No harness found yet" description="Scan this computer to find the copies of Claude Code, Codex, OpenCode and the others."
          action={<Button disabled={Boolean(c.state.commandLine) || Boolean(scan)} onClick={() => void h.scanComputer()}><Icon name="search" />Scan this computer</Button>} />
      ) : table ? <InstallationTable records={filtered} finder={finder} inventory={inventory} /> : body}
    </Panel>
  );
}
