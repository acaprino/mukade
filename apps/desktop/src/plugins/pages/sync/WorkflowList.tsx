/** Read the profile without opening an editor, starting an AI request or applying changes. */
import * as React from 'react';
import { Badge, Button, Cell, Cluster, Column, Heading, Loading, Skeleton, Split, Text, ToggleGroup, ToggleGroupItem } from '@acaprino/sigrid/primitives';
import { Disclosure, ItemList, ItemRow, Note, SearchField } from '@acaprino/sigrid/components';
import { useRegistry } from '../../registry.tsx';
import { message, plural } from '../../format.ts';
import { filterWorkflows, workflowRows, type Preview, type WorkflowFilter } from './workflows.ts';

// Keep package projects within reach on profiles with hundreds of goals. Search always covers every goal.
const INITIAL_ROWS = 8;

export function WorkflowList({ targetId, configure }: {
  targetId: string;
  configure(data: Preview, goalId?: string): void;
}) {
  const { request, snapshot } = useRegistry();
  const [attempt, retry] = React.useState(0);
  const [data, setData] = React.useState<Preview | null>(null);
  const [error, fail] = React.useState('');
  const [query, search] = React.useState('');
  const [filter, select] = React.useState<WorkflowFilter>('all');
  const [expanded, expand] = React.useState(false);
  React.useEffect(() => {
    let live = true;
    setData(null);
    fail('');
    request<Preview>('orchestration', { target_id: targetId }).then(
      result => { if (live) setData(result); },
      e => { if (live) fail(message(e)); },
    );
    return () => { live = false; };
  }, [request, targetId, snapshot?.registry.revision, snapshot?.sync.observation, snapshot?.sync.last_sync, attempt]);

  const rows = React.useMemo(() => data ? workflowRows(data) : [], [data]);
  const paused = rows.filter(row => row.reason).length;
  const visible = filterWorkflows(rows, query, filter);
  const limited = visible.length > INITIAL_ROWS && !query.trim() && filter === 'all';
  const policies = data?.routes.policies ?? [];
  const activePolicies = new Set(data?.active.policies);
  const loading = !data && !error;
  return (
    <Column gap="md">
      <Split>
        <Cluster>
          <Heading level={2}>Native workflows</Heading>
          {data ? <Text variant="note" role="status">{rows.length - paused} active · {paused} paused</Text> : null}
        </Cluster>
        <Cluster gap="sm">
          <Button variant="outline" disabled={loading} onClick={() => retry(n => n + 1)}>Refresh</Button>
          <Button disabled={!data} onClick={() => data && configure(data)}>Configure…</Button>
        </Cluster>
      </Split>
      {error ? <Note tone="error" title="Could not read this profile">{error}</Note> : null}
      {loading ? <Loading label="Reading workflows"><Skeleton line /><Skeleton width="60%" line /></Loading> : null}
      {data && rows.length === 0 ? (
        <Text variant="soft">{Object.values(data.catalog.skills).some(skill => !skill.explicit_only)
          ? 'Choose Configure to match a goal to installed skills. You can also add rules for every session.'
          : 'No automatic skills available. Install or enable a plugin in Plugins, then refresh.'}</Text>
      ) : null}
      {data && rows.length > 0 ? (
        <>
          <Cluster gap="sm">
            <Cell grow>
              <SearchField aria-label="Filter workflows" placeholder="Find a goal, skill or shortcut" value={query} onValueChange={search} />
            </Cell>
            <ToggleGroup aria-label="Workflow status" value={filter} onValueChange={select}>
              <ToggleGroupItem value="all">All</ToggleGroupItem>
              <ToggleGroupItem value="active">Active</ToggleGroupItem>
              <ToggleGroupItem value="paused">Paused</ToggleGroupItem>
            </ToggleGroup>
          </Cluster>
          {visible.length ? (
            <ItemList aria-label="Saved workflows" flush divided>
              {(limited && !expanded ? visible.slice(0, INITIAL_ROWS) : visible).map(({ goal, steps, reason }) => (
                <ItemRow key={goal.id} title={goal.goal} wrapTitle
                  description={steps.map((step, i) => `${i + 1}. ${step}`).join(' → ')} wrapDescription
                  facts={[
                    ...(goal.command ? [{ text: `Shortcut · ${goal.command}` }] : []),
                    ...(goal.exclude ? [{ text: `Skip when · ${goal.exclude}` }] : []),
                  ]}
                  end={<Badge tone={reason ? 'warning' : 'success'}>{reason ? 'Paused' : 'Active'}</Badge>}
                  below={reason ? <Text as="p" variant="note">{reason}</Text> : undefined}
                  onClick={() => configure(data, goal.id)}
                />
              ))}
            </ItemList>
          ) : <Text role="status" variant="muted">{query.trim() ? 'No matching workflows.' : `No ${filter} workflows.`}</Text>}
          {limited ? <Cluster><Button variant="outline" aria-expanded={expanded} onClick={() => expand(!expanded)}>
            {expanded ? 'Show fewer' : `Show all ${visible.length} workflows`}
          </Button></Cluster> : null}
        </>
      ) : null}
      {policies.length ? (
        <Disclosure label="Session rules" summary={plural(policies.length, 'rule')}>
          <ItemList aria-label="Session rules">
            {policies.map(key => <ItemRow key={key} plain title={data?.catalog.skills[key]?.name ?? key}
              description={activePolicies.has(key) ? 'Applies to every request' : 'Missing or changed. Review this rule in Configure.'}
              end={!activePolicies.has(key) ? <Badge tone="warning">Paused</Badge> : undefined} />)}
          </ItemList>
        </Disclosure>
      ) : null}
    </Column>
  );
}
