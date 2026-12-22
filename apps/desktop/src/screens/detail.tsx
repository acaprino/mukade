// The Overview tab of the selected session (session.tsx): its facts, the work it left on disk, its lineage (the sessions it came from
// and the ones it started), the rooms where a member is bound to it and, folded, its id and where it is stored.
import { useEffect, useMemo, useState } from 'react';
import { Tree, type TreeNode } from '@acaprino/sigrid/assemblies';
import { DescriptionList, Disclosure, ItemList, ItemRow, Note } from '@acaprino/sigrid/components';
import { Badge, Cluster, Column, Icon, Progress, Section, Text } from '@acaprino/sigrid/primitives';
import { boundTo, chatIndex, type RoomMember } from '../chatindex.ts';
import type { Controller } from '../controller.ts';
import { longTime } from '../time.ts';
import { ancestors, childrenText, kindText, mark } from '../tree.ts';
import type { Installation, SessionRow } from '../types.ts';
import { atRisk, isHosted, leaf, otherRows, repositoryError, repositoryLine } from '../work.ts';
import { useController } from './hooks.ts';

function Work({ c }: { c: Controller }) {
  const read = c.work;
  if (!read || read.kind === 'loading') return <Progress aria-label="Reading the work on disk" value={null} />;
  if (read.kind === 'error') return <Note tone="error" title={read.message} />;
  const { work } = read;
  return (
    <Column gap="md">
      <Text mono variant="muted">{work.folder}</Text>
      {work.note ? <Note tone="info" title={work.note} /> : null}
      {work.repositories.map((repo) => (
        <Column key={repo.path} gap="xs">
          <Cluster gap="sm">
            <Text variant="strong" title={repo.path}>{leaf(repo.path)}</Text>
            {atRisk(repo) ? <Badge tone="warning" title="Work that exists only in this folder">at risk</Badge> : null}
          </Cluster>
          {repositoryError(repo) ? <Note tone="warning" title={repositoryError(repo)!} /> : <Text variant="muted">{repositoryLine(repo)}</Text>}
          {otherRows(repo).map((other) => (
            other.error
              ? <Note key={other.title} tone="warning" title={`${other.kind} ${other.name}`}>{other.line}</Note>
              : <Text key={other.title} variant="muted" title={other.title}><Text variant="strong">{other.kind}</Text> {other.name} · {other.line}</Text>
          ))}
        </Column>
      ))}
    </Column>
  );
}

/** The sessions it came from, itself and the ones it started: a small tree, the session itself marked, each a press away. */
function lineage(rows: SessionRow[], row: SessionRow): TreeNode[] | null {
  const chain = ancestors(rows, row.id);
  const children = rows.filter((other) => other.parent === row.id && other.id !== row.id);
  if (!chain.length && !children.length) return null;
  const nodeOf = (one: SessionRow, below: TreeNode[]): TreeNode => {
    const marker = mark(one);
    return { id: one.id, name: one.title ?? one.id, icon: marker?.kind === 'fork' ? 'branch' : marker ? 'layers' : 'threads', meta: marker?.text, ...(below.length ? { children: below } : {}) };
  };
  let node = nodeOf(row, children.map((child) => nodeOf(child, [])));
  for (const id of [...chain].reverse()) node = nodeOf(rows.find((other) => other.id === id)!, [node]);
  return [node];
}

function InRooms({ c, harness, id }: { c: Controller; harness: string; id: string }) {
  const [found, setFound] = useState<RoomMember[]>([]);
  useEffect(() => {
    let live = true;
    chatIndex().catch(() => null).then((index) => { if (live) setFound(index ? boundTo(index, harness, id) : []); });
    return () => { live = false; };
  }, [harness, id]);
  if (!found.length) return null;
  return (
    <Section title={`In rooms · ${found.length}`} level={4} icon={<Icon name="threads" />}>
      <ItemList aria-label="Rooms where a member is bound to this session">
        {found.map(({ room, member }) => (
          <ItemRow
            key={`${room.room_id}:${member.member_id}`}
            title={room.name}
            description={`${member.name} · ${member.role}${member.left_at ? ' · left' : ''}${room.closed_at ? ' · closed' : ''}`}
            leading={<Icon name="threads" />}
            onClick={() => c.chat.openRoom(room.room_id, { member: member.member_id })}
          />
        ))}
      </ItemList>
    </Section>
  );
}

/** The overview of the session: what stands in its way, the facts a person looks for, the work it left, its family and its rooms. */
export function SessionOverview({ installation, row }: { installation: Installation; row: SessionRow }) {
  const c = useController();
  const s = c.state;
  const folder = row.cwd;
  useEffect(() => {
    if (folder) c.readWork(installation.key, row);
    else c.forgetWork();
  }, [c, installation.key, row.id, folder]);
  const tree = useMemo(() => lineage(s.rows, row), [s.rows, row]);
  const parent = row.parent === undefined ? undefined : s.rows.find((other) => other.id === row.parent);
  const children = childrenText(s.rows, row.id);
  return (
    <Column gap="lg" pad="lg">
      {row.unreadable
        ? isHosted(row)
          ? <Note tone="info" title="Hosted by ChatGPT">The conversation is not on this machine; the work it left is in its folder.</Note>
          : <Note tone="error" title="Cannot be read">{row.unreadable}</Note>
        : null}
      {row.live ? <Note tone="info" title="Open in a harness">This session is open in {installation.label}. A hop or export copies what is on disk now.</Note> : null}
      <DescriptionList
        aria-label="Facts of the session"
        items={[
          row.title ? { name: 'Title', value: row.title } : null,
          row.updated ? { name: 'Updated', value: longTime(row.updated) } : null,
          row.cwd ? { name: 'Folder', value: row.cwd, code: true } : null,
          { name: 'Kind', value: `${kindText(row)}${row.archived ? ', archived' : ''}` },
          children ? { name: 'Children', value: children } : null,
        ]}
      />
      {row.cwd ? <Section title="Work on disk" level={4} icon={<Icon name="branch" />}><Work c={c} /></Section> : null}
      {tree ? (
        <Section title="Lineage" level={4} icon={<Icon name="layers" />}>
          {/* The same tree for the whole family: the focus stays on the relative just chosen. */}
          <Tree key={tree[0]!.id} aria-label="Lineage" typeahead={false} nodes={tree} selected={row.id} defaultExpanded={[...ancestors(s.rows, row.id), row.id]} onSelect={(id) => { if (id !== row.id) c.pickSession(id); }} />
        </Section>
      ) : null}
      <InRooms c={c} harness={installation.harness} id={row.id} />
      <Disclosure label="Technical details" summary={row.id.slice(0, 8)}>
        <DescriptionList
          aria-label="Technical details of the session"
          items={[
            { name: 'Id', value: row.id, code: true },
            row.parent === undefined ? null : { name: 'Parent', value: parent ? row.parent : `${row.parent} (not listed)`, code: true },
            { name: 'Path', value: row.path, code: true },
            installation.store ? { name: 'Store', value: installation.store, code: true } : null,
            installation.engine ? { name: 'Engine', value: installation.engine, code: true } : null,
          ]}
        />
      </Disclosure>
    </Column>
  );
}
