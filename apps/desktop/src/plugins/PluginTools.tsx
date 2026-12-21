import * as React from 'react';
import { Button, Cluster, Column, Input, Select, Text } from '@acaprino/sigrid/primitives';
import { FormField } from '@acaprino/sigrid/components';
import { harnessNames, PLUGIN_HARNESSES } from './model.ts';
import { useRegistry } from './registry.tsx';
import { message } from './format.ts';
import { RefusalLine } from './errors.tsx';
import type { Plugin } from './types.ts';
import { useJobs } from './pages/project/write/useJobs.tsx';
import { BUDGET_HINT, checkBudget, costLabel, parseBudget } from './pages/project/write/jobs.ts';
import { ExtractDialog } from './pages/project/write/ExtractDialog.tsx';

export function PluginTools({ plugin, busy }: { plugin: Plugin; busy: boolean }) {
  const { snapshot, request, reload } = useRegistry();
  const jobs = useJobs();
  const [exporting, setExporting] = React.useState(false);
  const [harness, setHarness] = React.useState<string>(PLUGIN_HARNESSES.find(h => !plugin.distributions.some(d => d.harness === h)) ?? 'codex');
  const [budget, setBudget] = React.useState('2');
  const [sending, setSending] = React.useState(false);
  const [error, setError] = React.useState('');
  const project = plugin.resolved_project;
  const instructions = snapshot?.custom_instructions?.find(row => row.plugin_id === plugin.id);
  const job = jobs.jobs.find(row => row.plugin_id === plugin.id);
  const disabled = busy || sending;
  const reason = snapshot?.registry.settings.ai?.harness !== 'claude-code' ? 'Choose Claude Code in AI settings to adapt a plugin.'
    : jobs.running ? 'Another AI run is in progress.' : checkBudget(budget);
  async function send(action: () => Promise<void>) {
    setSending(true);
    setError('');
    try { await action(); } catch (e) { setError(message(e)); }
    finally { setSending(false); }
  }
  if (project) return (
    <Column gap="sm">
      <Text as="p" variant="note">To change this plugin or its instructions, open its .mp file in Plugin workflows.</Text>
      <Cluster><Button type="button" variant="outline" disabled={busy} onClick={() => setExporting(true)}>Export a build…</Button></Cluster>
      <ExtractDialog action="extract_plugin" id={plugin.id} name={plugin.name} digest={project.digest} harnesses={project.harnesses} open={exporting} onOpenChange={setExporting} />
    </Column>
  );
  return (
    <Column gap="sm">
      <Text as="p">Adapt this plugin with Claude Code</Text>
      <Text as="p" variant="note">Claude Code can read and write files and run shell commands with your permissions. It saves the build for the next sync. Add Markdown instructions before starting.</Text>
      <Cluster gap="sm">
        <Button type="button" variant="outline" disabled={disabled} onClick={() => send(async () => { await request('open_custom_instructions', { id: plugin.id }); await reload(); })}>Open instructions folder</Button>
        <Button type="button" variant="outline" disabled={disabled} onClick={reload}>Refresh</Button>
      </Cluster>
      {instructions?.files.length ? <Text as="p" variant="note">{instructions.files.join(', ')}</Text> : null}
      {instructions?.stale_harnesses.length ? <Text as="p">Adapt again for {instructions.stale_harnesses.map(h => harnessNames[h] ?? h).join(', ')}.</Text> : null}
      {instructions?.error ? <RefusalLine>{instructions.error}</RefusalLine> : null}
      <Select aria-label="Build for" options={PLUGIN_HARNESSES.map(value => ({ value, label: harnessNames[value] ?? value }))} value={harness} onValueChange={setHarness} />
      <FormField label="Budget in USD" help={BUDGET_HINT}>
        <Input short="sm" inputMode="decimal" value={budget} onChange={event => setBudget(event.currentTarget.value)} />
      </FormField>
      {job ? <Text as="p">{job.phase} · {job.message}</Text> : null}
      {job?.status === 'running' ?
        <Button type="button" variant="outline" disabled={sending || jobs.cancelling.includes(job.id)} onClick={() => send(() => jobs.cancel(job.id))}>Cancel adaptation</Button> :
        <Button type="button" variant="outline" disabled={disabled || !!reason || !!instructions?.error} onClick={() => send(() => jobs.start('adapt', { id: plugin.id, harness, budget_usd: parseBudget(budget) }))}>{costLabel('Adapt with AI', budget)}</Button>}
      {busy || reason ? <Text variant="note">{busy ? 'Finish editing before starting a run.' : reason}</Text> : null}
      {error ? <RefusalLine>{error}</RefusalLine> : null}
    </Column>
  );
}
