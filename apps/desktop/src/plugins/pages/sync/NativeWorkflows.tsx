import * as React from 'react';
import { Button, Cluster, Column, Heading, Input, Select, Text, Textarea } from '@acaprino/sigrid/primitives';
import { Dialog, FormField, Note, SettingRow } from '@acaprino/sigrid/components';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from '../../registry.tsx';
import { registryWrite } from '../../registryWrite.ts';
import { useSync } from '../../useSync.tsx';
import { message } from '../../format.ts';
import { RefusalLine } from '../../errors.tsx';
import type { Target } from '../../types.ts';
import { availableSuggestions, choices, moveEarlier, type Goal, type Preview, type Routes } from './workflows.ts';

function Steps({ data, draft, intent, change }: {
  data: Preview; draft: Routes; intent?: Goal; change(steps: string[]): void;
}) {
  const options = choices(data, draft, intent);
  const [picked, pick] = React.useState('');
  const key = options.find(item => item.value === picked)?.value ?? options[0]?.value;
  const keys = intent?.steps ?? draft.policies;
  return (
    <Column gap="sm">
      {keys.map((name, i) => (
        <SettingRow key={name} label={`${i + 1}. ${name}`} description={data.catalog.skills[name]?.description || undefined}
          control={<Cluster gap="xs">
            {i > 0 ? <Button type="button" size="sm" variant="outline" aria-label={`Move ${name} earlier`} onClick={() => change(moveEarlier(keys, name))}>Move up</Button> : null}
            <Button type="button" size="sm" variant="outline" aria-label={`Remove ${name}`} onClick={() => change(keys.filter(k => k !== name))}>Remove</Button>
          </Cluster>} />
      ))}
      {key ? (
        <Cluster>
          <Select aria-label={intent ? 'Next skill' : 'Session policy'} options={options} value={key} onValueChange={pick} />
          <Button type="button" variant="outline" onClick={() => change([...keys, key])}>{intent ? 'Add step' : 'Add policy'}</Button>
        </Cluster>
      ) : null}
      {key && data.catalog.skills[key]?.description ? <Text variant="note">{data.catalog.skills[key].description}</Text> : null}
    </Column>
  );
}

function Editor({ data, draft, edit }: { data: Preview; draft: Routes; edit(routes: Routes): void }) {
  const [selected, select] = React.useState('');
  const goal = draft.intents.find(item => item.id === selected) ?? draft.intents[0];
  const suggestions = availableSuggestions(draft, data.suggestions);
  const explicit = Object.entries(data.catalog.skills).filter(([, skill]) => skill.explicit_only);
  const automatic = Object.entries(data.catalog.hooks);
  function add(items: Goal[]): void {
    edit({ ...draft, intents: [...draft.intents, ...items] });
    select(items[0].id);
  }
  function change(patch: Partial<Goal>): void {
    edit({ ...draft, intents: draft.intents.map(item => item === goal ? { ...item, ...patch } : item) });
  }
  return (
    <Column gap="lg">
      {data.active.warnings.map(w => <Note key={w} tone="warning" title={w} />)}
      <Column gap="sm">
        <Heading level={3}>Goals and workflows</Heading>
        <Text variant="note">Start from installed descriptions or describe a result. Aim for 3–15 distinct goals for a broad plugin. A single purpose needs only one.</Text>
        <Cluster>
          {suggestions.length ? <Button type="button" variant="outline" onClick={() => add(suggestions)}>Use {suggestions.length} suggested goals</Button> : null}
          <Button type="button" variant="outline" disabled={!choices(data, draft, { steps: [] }).length}
            onClick={() => add([{ id: crypto.randomUUID(), goal: '', command: '', exclude: '', steps: [] }])}>New goal</Button>
        </Cluster>
        {goal ? (
          <>
            <FormField label={`Edit a goal (${draft.intents.length})`}>
              <Select options={draft.intents.map(item => ({ value: item.id, label: item.goal.slice(0, 90) || 'New goal' }))} value={goal.id} onValueChange={select} />
            </FormField>
            <FormField label="When the user wants to" required>
              <Input value={goal.goal} maxLength={1024} placeholder="Make checkout easier to follow" onChange={e => change({ goal: e.currentTarget.value })} />
            </FormField>
            <FormField label="Skip when">
              <Input value={goal.exclude} maxLength={1024} placeholder="They only want to read a receipt" onChange={e => change({ exclude: e.currentTarget.value })} />
            </FormField>
            <FormField label="Optional shortcut" help="Enter a name without the slash. The assistant can also recognize the goal from the request.">
              <Input value={goal.command} maxLength={100} placeholder="checkout" onChange={e => change({ command: e.currentTarget.value })} />
            </FormField>
            <Steps key={goal.id} data={data} draft={draft} intent={goal} change={steps => change({ steps })} />
            <Button type="button" variant="outline" onClick={() => edit({ ...draft, intents: draft.intents.filter(item => item !== goal) })}>Remove goal</Button>
          </>
        ) : null}
      </Column>
      <Column gap="sm">
        <Heading level={3}>Session rules</Heading>
        <Text variant="note">Choose only trusted instructions that should apply from the first message. Remove a skill from workflows before making it a session rule.</Text>
        <Steps data={data} draft={draft} change={policies => edit({ ...draft, policies })} />
      </Column>
      {explicit.length ? <Text variant="note">Manual only · {explicit.map(([name]) => name).join(', ')}</Text> : null}
      {automatic.map(([plugin, events]) => <Text key={plugin} variant="note">{plugin} · Native hooks · {events.join(', ')}</Text>)}
      {!Object.keys(data.catalog.skills).length ? <Text>No installed native skills found. Check the enabled plugins in this profile.</Text> : null}
    </Column>
  );
}

function delivery(data: Preview): string {
  return data.delivery === 'managed'
    ? 'Run Check and Apply in Sync, then start a new Codex session.'
    : `Connect a compatible SessionStart hook to mukade plugins session_start --input <file> with target_id “${data.target_id}” in the JSON file. Hook setup is manual.`;
}

export function NativeWorkflows({ target, dirty = false }: { target: Target; dirty?: boolean }) {
  const { request } = useRegistry();
  const { adopt } = useSync();
  const notify = useNotify();
  const [data, setData] = React.useState<Preview | null>(null);
  const [draft, edit] = React.useState<Routes | null>(null);
  const [review, setReview] = React.useState<Preview | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [error, fail] = React.useState('');
  const disabled = dirty || !target.enabled;
  function close(): void {
    setData(null);
    edit(null);
    setReview(null);
    fail('');
  }
  async function run(): Promise<void> {
    setBusy(true);
    fail('');
    try {
      if (review) {
        const saved = await registryWrite(request, review.revision, 'save_orchestration', {
          target_id: review.target_id, routes: review.routes, confirm: review.review,
        });
        adopt(saved);
        notify(`Workflows saved for ${target.name}. ${delivery(review)}`);
        close();
      } else {
        const result = await request<Preview>('orchestration', { target_id: target.id, ...(draft ? { routes: draft } : {}) });
        if (data && result.revision !== data.revision) throw new Error('The saved profile changed. Reopen workflows to review the latest version.');
        if (draft) setReview(result);
        else { setData(result); edit(result.routes); }
      }
    } catch (e) { fail(message(e)); }
    finally { setBusy(false); }
  }
  const problem = error ? <RefusalLine>{error}</RefusalLine> : null;
  return (
    <Column gap="xs">
      <SettingRow label="Native workflows"
        description={dirty ? 'Save the harness first.' : !target.enabled ? 'Enable this profile first.' : 'Match requests to installed skills and choose rules for every session.'}
        control={<Button type="button" loading={!data && busy} disabled={disabled} onClick={() => void run()}>Configure…</Button>} />
      {!data ? problem : null}
      {data && draft ? (
        <Dialog drawer open onOpenChange={open => { if (!open && !busy) close(); }}
          title={`${review ? 'Review instructions' : 'Native workflows'} · ${target.name}`}
          description={review ? delivery(review) : 'The harness keeps the original plugin names, commands and hooks.'}
          footer={<>
            <Button type="button" variant="outline" disabled={busy} onClick={() => { if (review) { setReview(null); fail(''); } else close(); }}>{review ? 'Back' : 'Cancel'}</Button>
            <Button type="button" loading={busy} disabled={disabled} onClick={() => void run()}>{review ? 'Approve and save' : 'Preview instructions'}</Button>
          </>}>
          <Column gap="md">
            {review ? <>
              {review.active.warnings.map(w => <Note key={w} tone="warning" title={w} />)}
              <FormField label="Native session instructions" help="Read the entire text before approving it.">
                <Textarea readOnly mono rows={14} value={review.active.prompt || 'No new session instructions. Existing native workflow instructions will be cleared.'} />
              </FormField>
            </> : busy ? <Text role="status">Reading the current skills…</Text> : <Editor data={data} draft={draft} edit={edit} />}
            {problem}
          </Column>
        </Dialog>
      ) : null}
    </Column>
  );
}
