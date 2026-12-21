// Everything about plugins, in the four sections of the sidebar (screens/sidebar.tsx): Library (the plugins kept up to date on each
// harness), Workflows (the goals and session rules of a harness profile), Projects (the .mp packages made or maintained here) and
// Activity (what Mukade did and why). They share the registry: while it cannot be read, each says so in its own place.
import * as React from 'react';
import { Button, Column, Icon, Loading, Select, Skeleton } from '@acaprino/sigrid/primitives';
import { Empty, Note } from '@acaprino/sigrid/components';
import { Panel } from '@acaprino/sigrid/layout';
import { PLUGIN_SECTIONS } from '../screens/sidebar.tsx';
import type { PluginSection } from '../state.ts';
import { AddHarnessDialog } from './AddHarnessDialog.tsx';
import { Activity } from './pages/activity/Activity.tsx';
import { Projects } from './pages/Projects.tsx';
import { NativeWorkflows } from './pages/sync/NativeWorkflows.tsx';
import { useRegistry } from './registry.tsx';
import { ReviewSheet } from './ReviewSheet.tsx';
import { Library, type SyncEntry } from './Sync.tsx';
import type { Target } from './types.ts';

function Workflows({ targets, profile, choose }: { targets: Target[]; profile: string; choose(id: string): void }) {
  const [adding, setAdding] = React.useState(false);
  const profiles = targets.filter(t => t.enabled);
  const target = profiles.find(t => t.id === profile) ?? profiles[0];
  return (
    <Panel title="Workflows" subtitle="Match requests to installed skills" actions={target ? (
      <Select aria-label="Harness profile" options={profiles.map(t => ({ label: t.name, value: t.id }))} value={target.id} onValueChange={choose} />
    ) : undefined}>
      {target ? <Column pad="lg"><NativeWorkflows key={target.id} target={target} overview /></Column> : (
        <Empty fill title={targets.length ? 'No harness is enabled' : 'First, add a harness'}
          description={targets.length ? 'Enable a harness in the Library to organize its installed plugins.' : 'Its installed skills can then be matched to your goals, in the order you choose.'}
          action={targets.length ? undefined : <Button onClick={() => setAdding(true)}><Icon name="plus" />Add harness</Button>} />
      )}
      <AddHarnessDialog open={adding} onOpenChange={setAdding} />
    </Panel>
  );
}

interface SectionProps {
  section: PluginSection;
  field: React.RefObject<HTMLInputElement | null>;
  entry?: SyncEntry;
  onEntered(): void;
  onAiSettings(): void;
}

function Section({ section, field, entry, onEntered, onAiSettings }: SectionProps) {
  // Kept while another section is shown.
  const [profile, choose] = React.useState('');
  const [query, setQuery] = React.useState('');
  const { snapshot, error, reload } = useRegistry();
  if (error || !snapshot) {
    return (
      <Panel title={PLUGIN_SECTIONS.find(one => one.id === section)!.label}>
        <Column pad="lg">
          {error
            ? <Note tone="error" title="The plugin registry could not be read" actions={<Button variant="outline" onAction={reload}><Icon name="refresh" />Retry</Button>}>{error}</Note>
            : <Loading label="Reading your plugins"><Skeleton line /><Skeleton width="60%" line /></Loading>}
        </Column>
      </Panel>
    );
  }
  switch (section) {
    case 'library': return <Library query={query} setQuery={setQuery} field={field} entry={entry} onEntered={onEntered} />;
    case 'workflows': return <Workflows targets={snapshot.registry.targets} profile={profile} choose={choose} />;
    case 'projects': return <Projects onAiSettings={onAiSettings} />;
    case 'activity': return <Panel title="Activity" subtitle="What Mukade did and why"><Column pad="lg"><Activity /></Column></Panel>;
  }
}

/** A review can open while the person is in any section (an install refused, a plan that took its time): its sheet is over all of them. */
export function PluginsScreen(props: SectionProps) {
  return <><Section {...props} /><ReviewSheet /></>;
}
