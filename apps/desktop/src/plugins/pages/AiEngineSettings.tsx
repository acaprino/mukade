import * as React from 'react';
import { useNotify } from '@acaprino/sigrid/shell';
import { Button, Cluster, Column, Icon, Input, Section, Select, Text } from '@acaprino/sigrid/primitives';
import { FormField } from '@acaprino/sigrid/components';
import type { AgentModel, AiSettings, Snapshot } from '../types.ts';
import { configuredAiAgents, harnessNames } from '../model.ts';
import { message } from '../format.ts';
import { useRegistry } from '../registry.tsx';
import { atRevision } from './project/write/DeleteDialog.tsx';

function useSaveSettings() {
  const { snapshot, request, adopt } = useRegistry();
  const notify = useNotify();
  const latest = React.useRef(snapshot);
  latest.current = snapshot;
  const [saving, setSaving] = React.useState(false);
  async function save(patch: {ai: Partial<AiSettings>}): Promise<boolean> {
    setSaving(true);
    try {
      adopt(await atRevision(request, latest.current, adopt, revision =>
        request<Snapshot>('settings', { revision, settings: patch })));
      return true;
    } catch (e) { notify(message(e), { kind: 'error' }); return false; }
    finally { setSaving(false); }
  }
  /** A change of some keys of `ai`: the service keeps the others. */
  const saveAi = (patch: Partial<AiSettings>) => save({ ai: patch });
  return { snapshot, saving, save, saveAi };
}
const ENGINES = [{ value: 'harness', label: 'A coding agent on this computer' }, { value: 'api', label: 'An OpenAI-compatible API' }];

/** The AI engine: what answers a simulation, the coding agent (taken from configured harnesses) that adapts a plugin and changes a project, the model it starts with, and the budget of a simulation. The key is never a setting: only the name of the
 * environment variable it is read from. A text is saved when it is left or confirmed with Enter; what the service refuses (`ai.rs`) is said and the field shows what is saved. */
export function AiEngineSettings() {
  const { snapshot, saving, saveAi } = useSaveSettings();
  const notify = useNotify();
  if (!snapshot?.registry.settings.ai) return null;
  const ai = snapshot.registry.settings.ai;
  const api = ai.engine === 'api';
  const { options, syncOnly } = configuredAiAgents(snapshot.registry.targets, ai.harness);
  const groups = syncOnly.length ? [{ label: 'Sync only (not an AI engine yet)', options: syncOnly.map(({ value, label }) => ({ value, label })) }] : undefined;
  return (
    <Section title="AI" icon={<Icon name="ai" />} gap="md">
      <FormField
        label="Simulations"
        help={api ? 'An OpenAI-compatible API answers the simulations of a project.' : 'The coding agent below answers the simulations of a project.'}
      >
        <Select aria-label="What answers a simulation" options={ENGINES} value={ai.engine} disabled={saving} onValueChange={value => void saveAi({ engine: value as AiSettings['engine'] })} />
      </FormField>
      <FormField
        label="Coding agent"
        help="Package synthesis uses Claude Code, Hermes Agent or OpenCode. Only Claude Code supports a spending limit and plugin adaptation. Simulations use Claude Code, Codex or the API."
      >
        <Select aria-label="Coding agent" options={options} groups={groups} value={ai.harness} disabled={saving} onValueChange={value => {
          const unsupported = syncOnly.find(o => o.value === value);
          if (unsupported) {
            notify(`${unsupported.name} is configured for plugin sync only and cannot run AI tasks yet.`);
            return;
          }
          void saveAi({ harness: value as AiSettings['harness'] });
        }} />
      </FormField>
      <AgentModelSetting key={ai.harness} harness={ai.harness} value={ai.harness_model} disabled={saving} onSave={harness_model => saveAi({ harness_model })} />
      <FormField
        label="Simulation budget"
        help="At most this many US dollars for one simulation, above 0 and at most 100."
      >
        <SavedText label="Simulation budget in US dollars" value={String(ai.budget_usd)} disabled={saving} short="xs" inputMode="decimal"
          onSave={text => saveAi({ budget_usd: Number(text.trim().replace(',', '.')) })} />
      </FormField>
      {api ? (
        <>
          <FormField label="API address" help="https, or http only on this computer.">
            <SavedText label="API address" value={ai.api_base} disabled={saving} mono onSave={text => saveAi({ api_base: text.trim() })} />
          </FormField>
          <FormField label="Model" help="The model the API answers with.">
            <SavedText label="Model" value={ai.model} disabled={saving} mono onSave={text => saveAi({ model: text.trim() })} />
          </FormField>
          <FormField label="Key variable" help="The name of the environment variable that holds the key. Never the key itself.">
            <SavedText label="Key variable" value={ai.api_key_env} disabled={saving} mono onSave={text => saveAi({ api_key_env: text.trim() })} />
          </FormField>
        </>
      ) : null}
    </Section>
  );
}

/** The model the coding agent starts with, one of those the agent itself lists (`models`): it is asked each time the page opens or the agent changes, and nothing is kept. An agent that cannot
 * list them says why here, in its own words, and a name can be typed meanwhile. */
function AgentModelSetting({ harness, value, disabled, onSave }: { harness: string; value: string; disabled: boolean; onSave(model: string): Promise<boolean> }) {
  const { request } = useRegistry();
  const [models, setModels] = React.useState<AgentModel[] | null>(null);
  const [error, setError] = React.useState('');
  const [asked, askAgain] = React.useReducer((n: number) => n + 1, 0);
  React.useEffect(() => {
    let live = true;
    setModels(null);
    setError('');
    request<{ models: AgentModel[] }>('models', { harness })
      .then(answer => { if (live) setModels(answer.models); })
      .catch(e => { if (live) setError(message(e)); });
    return () => { live = false; };
  }, [request, harness, asked]);

  const agent = harnessNames[harness] ?? harness;
  const use = 'What simulations, adaptations and project runs start with.';
  if (error) return (
    <Column gap="xs">
      <FormField
        label="Agent model"
        error={<Text pre>{`${agent} did not list its models. ${error}\nType the name of one, or leave it empty for ${agent}'s own.`}</Text>}
      >
        <SavedText label="Agent model" value={value} disabled={disabled} mono onSave={text => onSave(text.trim())} />
      </FormField>
      <Cluster>
        <Button variant="outline" onClick={askAgain}>Ask again</Button>
      </Cluster>
    </Column>
  );
  const chosen = models?.find(m => m.value === value);
  const state = !models ? `Asking ${agent} for its models…`
    : chosen ? chosen.description
    : value ? `${agent} does not list ${value}.`
    : `None is chosen: ${agent} picks one by itself, and not always the same.`;
  const options = [{ value: '', label: 'Not chosen' }, ...(value && !chosen ? [{ value, label: value }] : []), ...(models ?? []).map(m => ({ value: m.value, label: m.name }))];
  return (
    <FormField label="Agent model" help={`${use} ${state}`}>
      <Select aria-label="Agent model" options={options} value={value} disabled={disabled || !models} onValueChange={model => void onSave(model)} />
    </FormField>
  );
}

interface SavedTextProps {
  id?: string;
  'aria-describedby'?: string;
  'aria-invalid'?: boolean;
  label: string;
  value: string;
  disabled: boolean;
  mono?: boolean;
  short?: 'xs' | 'sm' | 'md';
  inputMode?: 'decimal';
  onSave(text: string): Promise<boolean>;
}

/** A text setting: edited in place, saved when it is left or confirmed with Enter, back to what is saved when the save is refused or Escape is pressed. */
function SavedText({ id, 'aria-describedby': describedBy, 'aria-invalid': invalid, label, value, disabled, mono, short, inputMode, onSave }: SavedTextProps) {
  const [draft, setDraft] = React.useState(value);
  React.useEffect(() => setDraft(value), [value]);
  // The text being saved: Enter commits and the blur that follows does not send it again.
  const sending = React.useRef<string | null>(null);
  async function commit(): Promise<void> {
    if (draft === value || sending.current === draft) return;
    sending.current = draft;
    try { if (!(await onSave(draft))) setDraft(value); } finally { sending.current = null; }
  }
  return <Input id={id} aria-describedby={describedBy} aria-invalid={invalid} aria-label={label} mono={mono} short={short} inputMode={inputMode} autoComplete="off" spellCheck={false} value={draft} disabled={disabled}
    onChange={e => setDraft(e.currentTarget.value)} onBlur={() => void commit()}
    onKeyDown={e => { if (e.key === 'Enter') void commit(); else if (e.key === 'Escape') setDraft(value); }} />;
}
