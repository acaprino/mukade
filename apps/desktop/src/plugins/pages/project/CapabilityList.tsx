/** Browse the combined package separately from the installed skills of a profile. */
import * as React from 'react';
import { Badge, Button, Cluster, Column, Heading, ScrollArea, Text } from '@acaprino/sigrid/primitives';
import { ItemList, ItemRow, SearchField } from '@acaprino/sigrid/components';
import { useProject } from '../../state/useProject.tsx';
import { capabilityRows, type ProjectData } from './data.ts';
import { StepList } from './Details.tsx';
import { litOf, type Outcome } from './graph-model.ts';

export function CapabilityList({ data, input, targets, outcome, query, search, narrow }: {
  data: ProjectData; input?: string; targets: readonly string[]; outcome: Outcome | null;
  query: string; search(value: string): void; narrow: boolean;
}) {
  const { view, select } = useProject();
  const known = React.useMemo(() => new Set(data.caps.map(c => c.id)), [data]);
  const rows = React.useMemo(() => capabilityRows(data, input ? targets : null, query), [data, input, targets, query]);
  const selected = view?.selected;
  const choose = (id: string) => select({ kind: 'capability', id });
  const result = !input && outcome?.kind === 'decision' ? outcome : null;
  const positions = litOf(result);
  // The example inspector and the wide simulation controls already show the complete sequence.
  const showSteps = result && (result.example !== null ? selected?.kind !== 'example' : narrow);
  return (
    <>
      {input ? <Cluster>
        <Text variant="strong">From {input}</Text>
        <Button size="sm" variant="outline" onClick={() => { search(''); select(null); }}>Show all</Button>
      </Cluster> : null}
      <SearchField aria-label="Filter capabilities" placeholder="Find a capability, entry or intent" value={query} onValueChange={search} />
      <ScrollArea aria-label="Package capabilities">
        <Column gap="lg" pad="sm">
          {showSteps ? (
            <Column gap="sm">
              <Heading level={3} size="small">{result.example ?? 'Simulation'}</Heading>
              {result.steps.length ? <StepList steps={result.steps} known={known} onCapability={choose} />
                : <Text variant="soft">{result.status === 'needs_clarification' ? 'Needs clarification' : 'No steps selected'}</Text>}
              {result.reason ? <Text variant="note">{result.reason}</Text> : null}
            </Column>
          ) : null}
          {rows.length ? (
            <ItemList aria-label="Capabilities" divided>
              {rows.map(({ cap, names }) => {
                const steps = positions.get(cap.id);
                return <ItemRow key={cap.id} title={cap.title} wrapTitle
                  description={cap.intents.find(intent => intent.description)?.description || cap.role || undefined}
                  wrapDescription
                  facts={[
                    ...(steps ? [{ text: <Badge>{steps.length === 1 ? 'Step' : 'Steps'} {steps.join(', ')}</Badge> }] : []),
                    ...(cap.id !== cap.title ? [{ text: cap.id }] : []),
                    ...names.map(text => ({ text })),
                  ]}
                  current={selected?.kind === 'capability' && selected.id === cap.id}
                  onClick={() => choose(cap.id)} />;
              })}
            </ItemList>
          ) : <Text variant="muted" role="status">{query.trim() ? 'No matching capabilities.' : 'This input contributes no capabilities.'}</Text>}
        </Column>
      </ScrollArea>
    </>
  );
}
