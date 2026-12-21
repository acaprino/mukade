import * as React from 'react';
import { Button, Cell, Cluster, Column, Heading, Input, Select, Text, Textarea } from '@acaprino/sigrid/primitives';
import { ReorderList } from '@acaprino/sigrid/reorder';
import { WorkflowList } from './WorkflowList.tsx';
import { api } from '../../../api.ts';
import type { HarnessView } from '../../../types.ts';
import { Dialog, Disclosure, FormField, Note, PermissionRequest, SettingRow } from '@acaprino/sigrid/components';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from '../../registry.tsx';
import { registryWrite } from '../../registryWrite.ts';
import { useSync } from '../../useSync.tsx';
import { message } from '../../format.ts';
import { RefusalLine } from '../../errors.tsx';
import type { Target } from '../../types.ts';
import { authoringPrompt, availableSuggestions, choices, moveEarlier, proposedRoutes, type Goal, type Preview, type Routes } from './workflows.ts';

function Steps({ data, draft, intent, change }: {
  data: Preview; draft: Routes; intent?: Goal; change(steps: string[]): void;
}) {
  const options = choices(data, draft, intent);
  const [picked, pick] = React.useState('');
  const key = options.find(item => item.value === picked)?.value ?? options[0]?.value;
  const keys = intent?.steps ?? draft.policies;
  const full = keys.length >= (intent ? 25 : 64);
  const label = (name: string) => {
    const skill = data.catalog.skills[name];
    return skill ? `${skill.name} · ${skill.plugin}` : name;
  };
  return (
    <Column gap="sm">
      {intent ? <Heading level={4} size="small">Steps in order</Heading> : null}
      {keys.length ? (
        <ReorderList aria-label={intent ? 'Workflow steps' : 'Session rules'} items={keys} itemId={name => name} itemName={label} onReorder={change}>
          {name => {
            const i = keys.indexOf(name);
            const skill = data.catalog.skills[name];
            return <>
              <Cell grow>
                <Column gap="xs">
                  <Text variant="strong" title={name}>{i + 1}. {label(name)}</Text>
                  {!skill || skill.explicit_only
                    ? <Text tone="danger">{skill ? 'Manual only' : 'Missing or disabled'}</Text>
                    : skill.description ? <Text variant="note">{skill.description}</Text> : null}
                </Column>
              </Cell>
              <Cluster gap="xs">
                {keys.length > 1 ? <Button type="button" size="sm" variant="ghost" disabled={i === 0} aria-label={`Move ${name} earlier`} onClick={() => change(moveEarlier(keys, name))}>Move up</Button> : null}
                <Button type="button" size="sm" variant="outline" aria-label={`Remove ${name}`} onClick={() => change(keys.filter(k => k !== name))}>Remove</Button>
              </Cluster>
            </>;
          }}
        </ReorderList>
      ) : intent ? <Text variant="note">Choose the first skill for this goal.</Text> : null}
      {full ? <Text variant="note">{intent ? 'A workflow can have up to 25 steps.' : 'A profile can have up to 64 session rules.'}</Text> : key ? (
        <Cluster>
          <Select aria-label={intent ? 'Next skill' : 'Session policy'} options={options} value={key} onValueChange={pick} />
          <Button type="button" variant="outline" onClick={() => change([...keys, key])}>{intent ? 'Add step' : 'Add policy'}</Button>
        </Cluster>
      ) : null}
      {!full && key && data.catalog.skills[key]?.description ? <Text variant="note">{data.catalog.skills[key].description}</Text> : null}
    </Column>
  );
}

function Editor({ data, draft, edit, busy, selected, select }: {
  data: Preview; draft: Routes; edit(routes: Routes): void; busy: boolean; selected: string; select(id: string): void;
}) {
  if (busy) return <Text role="status">Reading the current skills…</Text>;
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
    ? 'In the Library, choose Check now and apply the reviewed changes. Start a new Codex session.'
    : `Connect a compatible SessionStart hook to mukade plugins session_start --input <file> with target_id “${data.target_id}” in the JSON file. Hook setup is manual.`;
}

function Author({ data, draft, send, back, busy }: { data: Preview; draft: Routes; send(harness: string, prompt: string): void; back(): void; busy: boolean }) {
  const [inventory, setInventory] = React.useState<HarnessView[]>([]);
  const [name, select] = React.useState('');
  const [outcome, change] = React.useState('');
  const [error, fail] = React.useState('');
  const [reading, read] = React.useState(true);
  React.useEffect(() => {
    let live = true;
    api.harnessInventory().then(rows => { if (live) setInventory(rows.filter(row => row.ask_session)); },
      e => { if (live) fail(message(e)); }).finally(() => { if (live) read(false); });
    return () => { live = false; };
  }, []);
  if (busy) return <Text role="status">Drafting workflows…</Text>;
  const selected = inventory.find(row => row.id === name) ?? inventory[0];
  const prompt = authoringPrompt(data, draft, outcome.trim());
  if (reading) return <Text role="status">Finding installed assistants…</Text>;
  if (error || !selected) return <RefusalLine>{error || 'No installed assistant supports a temporary request with tools disabled. Go back to use local suggestions.'}</RefusalLine>;
  return (
    <Column gap="md">
      <FormField label="Draft with">
        <Select options={inventory.map(row => ({ value: row.id, label: row.display }))} value={selected.id} onValueChange={select} />
      </FormField>
      <FormField label="What would you like the assistant to handle?" help="Leave blank to organize all available skills.">
        <Textarea rows={3} value={outcome} placeholder="People get lost during checkout. Review the flow and propose changes before editing." onChange={e => change(e.currentTarget.value)} />
      </FormField>
      <Disclosure label="Exact text to send" summary={`${prompt.length.toLocaleString()} characters`}>
        <Text as="p" variant="soft" pre selectable>{prompt}</Text>
      </Disclosure>
      {new TextEncoder().encode(prompt).length > 96 * 1024 ? <RefusalLine>This catalog exceeds the 96 KiB request limit. Go back to use local suggestions.</RefusalLine> : (
        <PermissionRequest title={`Ask ${selected.display} once?`} target="Draft workflows"
          reason="One temporary request with tools disabled. You can edit the proposal before saving."
          caution={{ title: 'The provider may receive and retain this text. Charges may apply.', text: 'Check the request, current goals, skill identifiers and descriptions for private data.' }}
          allowLabel="Send once" denyLabel="Back to editor" onAllow={() => send(selected.id, prompt)} onDeny={back} />
      )}
    </Column>
  );
}

export function NativeWorkflows({ target, dirty = false, overview = false }: { target: Target; dirty?: boolean; overview?: boolean }) {
  const { request } = useRegistry();
  const { adopt } = useSync();
  const notify = useNotify();
  const [data, setData] = React.useState<Preview | null>(null);
  const [draft, edit] = React.useState<Routes | null>(null);
  const [selected, select] = React.useState('');
  const [author, setAuthor] = React.useState(false);
  const [review, setReview] = React.useState<Preview | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [error, fail] = React.useState('');
  const disabled = dirty || !target.enabled;
  function configure(preview: Preview, goalId = ''): void {
    fail('');
    select(goalId);
    setData(preview);
    edit(preview.routes);
  }
  function close(): void {
    setAuthor(false);
    setData(null);
    edit(null);
    setReview(null);
    fail('');
  }
  async function run(ask?: { harness: string; prompt: string }): Promise<void> {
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
        let routes: unknown = draft;
        if (ask && draft) {
          const answer = await api.askSession(ask.harness, ask.prompt);
          if (answer.leftover) notify(`The assistant left temporary session data. ${answer.leftover}`, { kind: 'error' });
          routes = proposedRoutes(answer.text, draft);
        }
        const result = await request<Preview>('orchestration', { target_id: target.id, ...(routes ? { routes } : {}) });
        if (data && result.revision !== data.revision) throw new Error('The saved profile changed. Reopen workflows to review the latest version.');
        if (draft) { edit(result.routes); setReview(result); setAuthor(false); }
        else configure(result);
      }
    } catch (e) { fail(message(e)); }
    finally { setBusy(false); }
  }
  const problem = error ? <RefusalLine>{error}</RefusalLine> : null;
  return (
    <Column gap="xs">
      {overview ? <WorkflowList targetId={target.id} configure={configure} /> : <SettingRow label="Native workflows"
        description={dirty ? 'Save the harness first.' : !target.enabled ? 'Enable this profile first.' : 'Match requests to installed skills and choose rules for every session.'}
        control={<Button type="button" loading={!data && busy} disabled={disabled} onClick={() => void run()}>Configure…</Button>} />}
      {!data ? problem : null}
      {data && draft ? (
        <Dialog drawer open onOpenChange={open => { if (!open && !busy) close(); }}
          title={`${review ? 'Review instructions' : author ? 'Draft with AI' : 'Native workflows'} · ${target.name}`}
          description={review ? delivery(review) : 'The harness keeps the original plugin names, commands and hooks.'}
          footer={<>
            <Button type="button" variant="outline" disabled={busy} onClick={() => { if (review || author) { setReview(null); setAuthor(false); fail(''); } else close(); }}>{review || author ? 'Back' : 'Cancel'}</Button>
            {!author && !review && choices(data, draft, { steps: [] }).length > 0 ? <Button type="button" variant="outline" disabled={busy} onClick={() => { fail(''); setAuthor(true); }}>Draft with AI…</Button> : null}
            {!author ? <Button type="button" loading={busy} disabled={disabled} onClick={() => void run()}>{review ? 'Approve and save' : 'Preview instructions'}</Button> : null}
          </>}>
          <Column gap="md">
            {review ? <>
              {review.active.warnings.map(w => <Note key={w} tone="warning" title={w} />)}
              {Object.entries(review.changed_steps).map(([name, body]) => (
                <FormField key={name} label={`Changed · ${name}`}>
                  <Textarea readOnly mono rows={6} value={body} />
                </FormField>
              ))}
              {Object.entries(review.active.covered_policies).map(([name, body]) => (
                <FormField key={name} label={name} help="Already supplied. By approving, you allow Mukade to add these instructions if the original copy disappears.">
                  <Textarea readOnly mono rows={6} value={body} />
                </FormField>
              ))}
              <FormField label="Native session instructions" help="Read the entire text before approving it.">
                <Textarea readOnly mono rows={14} value={review.active.prompt || 'No additional native text is needed for this selection.'} />
              </FormField>
            </> : author ? <Author busy={busy} data={data} draft={draft} send={(harness, prompt) => void run({ harness, prompt })} back={() => { setAuthor(false); fail(''); }} />
              : <Editor busy={busy} data={data} draft={draft} edit={edit} selected={selected} select={select} />}
            {problem}
          </Column>
        </Dialog>
      ) : null}
    </Column>
  );
}
