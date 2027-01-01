import { PluginTools } from './PluginTools.tsx';
import { api } from '../api.ts';
import * as React from 'react';
import { Button, Cell, Checkbox, Cluster, Column, Icon, Input, RadioGroup, RadioGroupItem, Select, Text } from '@acaprino/sigrid/primitives';
import { Dialog, Disclosure, FormField } from '@acaprino/sigrid/components';
import type { Distribution, Plan, Plugin, Snapshot, Target, Transport } from './types.ts';
import { harnessNames, PLUGIN_HARNESSES } from './model.ts';
import { focusContent, useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from './registry.tsx';
import { message } from './format.ts';
import { NotSaved, RefusalLine } from './errors.tsx';
import { registryWrite } from './registryWrite.ts';
import { useSync } from './useSync.tsx';
// ---------- the form of a plugin (shared with Add plugin) ----------

/** One prepared build, as a form row: `key` names the row, never the build. */
export interface BuildRow { key: number; harness: string; path: string; version: string }
/** What the person sees and types. `named`: the name was typed (or the plugin has one), so it no longer follows the source. */
export interface PluginForm { source: string; storePlugin: string; name: string; named: boolean; targets: string[]; policy: Plugin['policy']; pinned: string; builds: BuildRow[] }

let rowKeys = 0;
/** A new build row: a harness (Codex until the person says another), no folder, no version. */
export const blankBuild = (harness = 'codex'): BuildRow => ({ key: ++rowKeys, harness, path: '', version: '' });

/** The form of a plugin, or of a new one: no harness selected, the latest release, nothing else. */
export function formOf(plugin: Plugin | null | undefined): PluginForm {
  return {
    source: plugin?.source ?? '',
    storePlugin: plugin?.store_plugin ?? '',
    name: plugin?.name ?? '',
    named: !!plugin?.name,
    targets: plugin ? [...plugin.targets] : [],
    policy: plugin?.policy ?? 'stable',
    pinned: plugin?.pinned_version ?? '',
    builds: (plugin?.distributions ?? []).map(d => ({ key: ++rowKeys, harness: d.harness, path: d.path, version: d.version })),
  };
}

const targetsKey = (form: PluginForm): string => JSON.stringify([...form.targets].sort());
const buildsKey = (form: PluginForm): string => JSON.stringify(form.builds.map(b => [b.harness, b.path.trim(), b.version.trim()]));
/** Whether the person changed anything: the form against the form the drawer opened on. */
export const changed = (base: PluginForm, form: PluginForm): boolean =>
  base.source.trim() !== form.source.trim() || base.storePlugin.trim() !== form.storePlugin.trim() || base.name.trim() !== form.name.trim() || targetsKey(base) !== targetsKey(form) || base.policy !== form.policy
  || base.pinned.trim() !== form.pinned.trim() || buildsKey(base) !== buildsKey(form);

/** Use the selected file, folder or repository as the default name. */
export const lastPart = (source: string): string => (source.trim().split(/[\\/#]/).filter(Boolean).pop() ?? '').replace(/\.git$/i, '');
export const harnessList = (harnesses: readonly string[]): string => harnesses.map(h => harnessNames[h] ?? h).join(', ');
export function BuildAvailability({ harnesses }: { harnesses: readonly string[] }) {
  const missing = PLUGIN_HARNESSES.filter(h => !harnesses.includes(h));
  return <>
    <Text>Included · {harnessList(harnesses) || 'None'}</Text>
    {missing.length ? <Text variant="note">Missing · {harnessList(missing)}</Text> : null}
  </>;
}

const piSource = (source: string): boolean => /^(npm|git):/.test(source.trim());

/** The form after a change. A new plugin is named after its source until a name is typed. */
export function nextForm(form: PluginForm, patch: Partial<PluginForm>): PluginForm {
  const next = { ...form, ...patch };
  if (patch.source !== undefined && patch.source !== form.source) next.storePlugin = '';
  if (patch.source !== undefined) {
    const pin = /^(?:npm|git):.+@([^@/]+)$/.exec(patch.source.trim());
    if (pin) {
      next.policy = 'pinned';
      next.pinned = pin[1];
    } else if (piSource(form.source) || piSource(patch.source)) {
      next.policy = 'stable';
      next.pinned = '';
    }
  }
  if (patch.storePlugin && !form.named) next.name = patch.storePlugin;
  if (patch.name !== undefined) next.named = true;
  else if (patch.source !== undefined && !form.named) next.name = lastPart(patch.source);
  return next;
}

/** What is wrong with a form, in the words of the Imago window, by field. */
export type Problems = Partial<Record<'source' | 'name' | 'pinned' | 'builds', string>>;
export function problemsOf(form: PluginForm): Problems {
  const found: Problems = {};
  if (!form.source.trim()) found.source = 'Enter where the plugin comes from.';
  if (!form.name.trim()) found.name = 'Give the plugin a name.';
  if (piSource(form.source)) return found;
  if (form.policy === 'pinned' && !form.pinned.trim()) found.pinned = 'A pinned plugin needs a version.';
  if (form.builds.some(b => !b.path.trim() || !b.version.trim())) found.builds = 'Each build needs a folder and a version.';
  else if (new Set(form.builds.map(b => b.harness)).size !== form.builds.length) found.builds = 'Only one build per harness.';
  return found;
}

/** The id of a field of a form made with `useId`: the same name builds the field and finds it again to give it the focus. */
export const fieldId = (ids: string, key: string): string => `${ids}-${key}`;
const PROBLEM_ORDER = ['source', 'name', 'pinned', 'builds'] as const;
/** Gives the focus to the first field of the form that is wrong, in the order the form shows them. */
export function focusProblem(ids: string, form: PluginForm, problems: Problems): void {
  const first = PROBLEM_ORDER.find(key => problems[key]);
  if (!first) return;
  let id = fieldId(ids, first);
  if (first === 'builds') {
    const row = form.builds.find(b => !b.path.trim()) ?? form.builds.find(b => !b.version.trim()) ?? form.builds[0];
    if (row) id = fieldId(ids, `build-${row.key}-${row.path.trim() ? (row.version.trim() ? 'harness' : 'version') : 'path'}`);
  }
  setTimeout(() => document.getElementById(id)?.focus(), 0);
}

/** The harnesses ticked in the form, in the order the registry lists them (a harness the registry no longer lists keeps its place at the end). */
const targetIds = (form: PluginForm, targets: readonly Target[]): string[] => [
  ...targets.map(t => t.id).filter(id => form.targets.includes(id)),
  ...form.targets.filter(id => !targets.some(t => t.id === id)),
];
const buildsOf = (rows: readonly BuildRow[], held: readonly Distribution[]): Distribution[] => rows.map(row => {
  const value = { harness: row.harness, path: row.path.trim(), version: row.version.trim() };
  const previous = held.find(d => d.harness === value.harness && d.path === value.path && d.version === value.version);
  return { ...previous, ...value };
});

/** The plugin a form describes when it is a new one. */
export function newPlugin(id: string, form: PluginForm, targets: readonly Target[]): Plugin {
  return {
    id, name: form.name.trim(), source: form.source.trim(), store_plugin: form.storePlugin.trim() || undefined, policy: form.policy, pinned_version: form.pinned.trim(),
    targets: targetIds(form, targets), distributions: piSource(form.source) ? [] : buildsOf(form.builds, []),
  };
}

/** What a changed source leaves behind: the resolved source, version and revision of the old one, and when it was checked. */
const UPSTREAM = ['project', 'resolved_project', 'project_source_error', 'resolved_source', 'source_error', 'upstream_revision', 'upstream_version', 'last_checked', 'pin_lock', 'selection'] as const;

export function editedPlugin(latest: Plugin, base: PluginForm, form: PluginForm, targets: readonly Target[]): Plugin {
  const next: Plugin = { ...latest };
  const source = form.source.trim();
  if (form.storePlugin !== base.storePlugin) next.store_plugin = form.storePlugin.trim() || undefined;
  const moved = (source !== base.source.trim() && source !== latest.source) || next.store_plugin !== latest.store_plugin;
  if (source !== base.source.trim()) next.source = source;
  if (moved) {
    for (const key of UPSTREAM) delete next[key];
    next.distributions = [];
  }
  if (form.name.trim() !== base.name.trim()) next.name = form.name.trim();
  if (targetsKey(form) !== targetsKey(base)) next.targets = targetIds(form, targets);
  if (form.policy !== base.policy) next.policy = form.policy;
  if (form.pinned.trim() !== base.pinned.trim()) next.pinned_version = form.pinned.trim();
  if (!moved && !piSource(source) && buildsKey(form) !== buildsKey(base)) next.distributions = buildsOf(form.builds, latest.distributions);
  return next;
}

/** The registry revision a write carries: the one the window holds, or, before it holds any, the one the service says. */
export async function revisionOf(request: Transport, held: Snapshot | null): Promise<number> {
  return held ? held.registry.revision : (await request<Snapshot>('snapshot')).registry.revision;
}

/** A name as a title says it: very long names end in an ellipsis (the whole of it is in the Name field). */
export const shortName = (name: string, most = 48): string => { const chars = [...name]; return chars.length > most ? `${chars.slice(0, most - 1).join('')}…` : name; };

// ---------- the fields (shared with Add plugin) ----------

const HARNESS_OPTIONS = Object.entries(harnessNames).map(([value, label]) => ({ value, label }));
/** The options of a build's harness: the six kinds, and a harness a registry file names that the window does not know. */
const optionsFor = (harness: string): { value: string; label: string }[] => (HARNESS_OPTIONS.some(o => o.value === harness) ? HARNESS_OPTIONS : [...HARNESS_OPTIONS, { value: harness, label: harness }]);
const POLICIES: readonly { value: Plugin['policy']; label: string }[] = [
  { value: 'stable', label: 'Latest release' }, { value: 'pinned', label: 'Pinned version' }, { value: 'head', label: 'Latest commit' },
];
const isPolicy = (value: string): value is Plugin['policy'] => POLICIES.some(p => p.value === value);

/** A part of a form that opens and closes, its fields one under the other. */
export function Fold({ label, open, onToggle, children }: { label: string; open: boolean; onToggle(): void; children?: React.ReactNode }) {
  return <Disclosure label={label} open={open} onOpenChange={onToggle}><Column gap="md">{children}</Column></Disclosure>;
}

export interface PluginFieldsProps {
  /** The prefix of the ids of the fields (`useId` of the dialog). */
  ids: string;
  form: PluginForm;
  onChange(patch: Partial<PluginForm>): void;
  /** What is wrong, already filtered by whether the person tried to save. */
  problems: Problems;
  targets: readonly Target[];
  sourcePreview?: React.ReactNode;
  /** The plugin is in the list already: the Source hint says what a change of source does. */
  saved: boolean;
  /** Whether Advanced (the update policy and builds) is open: the dialog keeps it, so it stays open when the drawer shows another view and comes back. */
  advanced: boolean;
  onAdvanced(open: boolean): void;
}

/** Source, name, harnesses, update policy, and under Advanced the update policy and builds. */
export function PluginFields({ ids, form, onChange, problems, targets, saved, sourcePreview, advanced, onAdvanced }: PluginFieldsProps) {
  const [fileProblem, setFileProblem] = React.useState<string | null>(null);
  async function chooseFile(kind: 'folder' | 'project'): Promise<void> {
    setFileProblem(null);
    try {
      const path = await api.pick(kind);
      if (path) onChange({ source: path });
    } catch (e) { setFileProblem(message(e)); }
  }
  const add = React.useRef<HTMLButtonElement>(null);
  const toggle = (id: string, on: boolean): void => onChange({ targets: on ? (form.targets.includes(id) ? form.targets : [...form.targets, id]) : form.targets.filter(t => t !== id) });
  const editBuild = (key: number, patch: Partial<BuildRow>): void => onChange({ builds: form.builds.map(b => (b.key === key ? { ...b, ...patch } : b)) });
  const addBuild = (): void => {
    const row = blankBuild();
    onChange({ builds: [...form.builds, row] });
    requestAnimationFrame(() => document.getElementById(fieldId(ids, `build-${row.key}-harness`))?.focus());
  };
  const removeBuild = (key: number): void => {
    onChange({ builds: form.builds.filter(b => b.key !== key) });
    requestAnimationFrame(() => add.current?.focus());
  };
  return (
    <>
      <FormField
        id={fieldId(ids, 'source')}
        label="Source"
        required
        help={saved ? 'Changing the source removes the prepared builds. Check for updates after saving.' : 'Enter owner/repository, an HTTPS Git URL, a local folder or a .mp file. Append #folder for a subdirectory. For Pi use npm:name@1.2.3 or git:host/owner/repo@commit with a full commit.'}
        error={problems.source}
      >
        <Input name="source" mono autoFocus autoComplete="off" spellCheck={false} placeholder="https://github.com/owner/repository" value={form.source} onChange={e => { setFileProblem(null); onChange({ source: e.currentTarget.value }); }} />
      </FormField>
      <Cluster gap="sm">
        <Button type="button" variant="outline" size="sm" onAction={() => chooseFile('folder')}>Choose folder…</Button>
        <Button type="button" variant="outline" size="sm" onAction={() => chooseFile('project')}>Choose .mp file…</Button>
      </Cluster>
      {sourcePreview}
      {!piSource(form.source) && (saved || form.storePlugin) ? <FormField id={fieldId(ids, 'store')} label="Plugin in store" help="Leave blank for a direct plugin source.">
        <Input name="store_plugin" value={form.storePlugin} onChange={e => onChange({ storePlugin: e.currentTarget.value })} />
      </FormField> : null}
      {fileProblem ? <RefusalLine>{fileProblem}</RefusalLine> : null}
      <FormField id={fieldId(ids, 'name')} label="Name" required error={problems.name}>
        <Input name="name" autoComplete="off" value={form.name} onChange={e => onChange({ name: e.currentTarget.value })} />
      </FormField>
      <Column gap="sm" role="group" aria-labelledby={fieldId(ids, 'targets')}>
        <Text variant="strong" id={fieldId(ids, 'targets')}>Install on</Text>
        <Text as="p" variant="note">Select where you want this plugin. After saving, install it from its row in the Library.</Text>
        {targets.length ? targets.map(t => (
          <Checkbox key={t.id} id={fieldId(ids, `target-${t.id}`)} label={t.name} checked={form.targets.includes(t.id)} onCheckedChange={on => toggle(t.id, on === true)} />
        )) : <Text as="p" variant="muted">No harness yet. Add one in the Library.</Text>}
      </Column>
      {piSource(form.source) ? <Text variant="note">The Pi source sets the version or commit. Change the source to update it.</Text> : <Fold label="Updates and builds" open={advanced || !!problems.pinned || !!problems.builds} onToggle={() => onAdvanced(!advanced)}>
        <Column gap="sm">
          <Text variant="strong" id={fieldId(ids, 'policy')}>Updates</Text>
          <RadioGroup aria-labelledby={fieldId(ids, 'policy')} value={form.policy} onValueChange={value => { if (isPolicy(value)) onChange({ policy: value }); }}>
            {POLICIES.map(p => <RadioGroupItem key={p.value} value={p.value}>{p.label}</RadioGroupItem>)}
          </RadioGroup>
          {form.policy === 'pinned' ? (
            <FormField id={fieldId(ids, 'pinned')} label="Pinned version" error={problems.pinned}>
              <Input name="pinned_version" autoComplete="off" spellCheck={false} placeholder="0.4.1" value={form.pinned} onChange={e => onChange({ pinned: e.currentTarget.value })} />
            </FormField>
          ) : null}
        </Column>
        <Column gap="sm" role="group" aria-labelledby={fieldId(ids, 'builds')}>
          <Text variant="strong" id={fieldId(ids, 'builds')}>Prepared builds</Text>
          <Text as="p" variant="muted">Check for updates finds these builds automatically. You can also add a local build.</Text>
          {form.builds.map((row, i) => (
            <Column key={row.key} pad="md" gap="md" role="group" aria-label={`Build ${i + 1}`}>
              <FormField id={fieldId(ids, `build-${row.key}-harness`)} label="Harness">
                <Select options={optionsFor(row.harness)} value={row.harness} onValueChange={harness => editBuild(row.key, { harness })} />
              </FormField>
              <FormField id={fieldId(ids, `build-${row.key}-path`)} label="Build folder">
                <Input name="distribution_path" mono autoComplete="off" spellCheck={false} value={row.path} onChange={e => editBuild(row.key, { path: e.currentTarget.value })} />
              </FormField>
              <FormField id={fieldId(ids, `build-${row.key}-version`)} label="Version">
                <Input name="distribution_version" autoComplete="off" spellCheck={false} value={row.version} onChange={e => editBuild(row.key, { version: e.currentTarget.value })} />
              </FormField>
              <Cell align="start"><Button variant="outline" size="sm" aria-label={`Remove build ${i + 1}`} onClick={() => removeBuild(row.key)}><Icon name="delete" />Remove build</Button></Cell>
            </Column>
          ))}
          {problems.builds ? <RefusalLine>{problems.builds}</RefusalLine> : null}
          <Cell align="start"><Button ref={add} variant="outline" size="sm" onClick={addBuild}><Icon name="plus" />Add build</Button></Cell>
        </Column>
      </Fold>}
    </>
  );
}

/** The question before leaving a form with changes: its words, and its two buttons (Keep editing has the focus). */
export const DISCARD_NOTE = 'What you changed is not saved.';
export function DiscardFooter({ onKeep, onDiscard }: { onKeep(): void; onDiscard(): void }) {
  return (
    <>
      <Button variant="outline" autoFocus onClick={onKeep}>Keep editing</Button>
      <Button variant="destructive" onClick={onDiscard}>Discard changes</Button>
    </>
  );
}

// ---------- the dialog ----------

/** A failure of the last request, said inside the drawer. `saving`: it was a save, which says "Not saved". */
type View = 'form' | 'remove' | 'discard';
type Working = 'save' | 'reinstall' | 'remove';
interface Fault { text: string; saving: boolean }
interface Ui { view: View; fault: Fault | null; more: boolean; advanced: boolean }
const calm = (): Ui => ({ view: 'form', fault: null, more: false, advanced: false });
interface Session { id: string; open: boolean; known: boolean; base: PluginForm; form: PluginForm; tried: boolean; ui: Ui }
const opened = (id: string, open: boolean, plugin: Plugin | null): Session => { const form = formOf(plugin); return { id, open, known: plugin !== null, base: form, form, tried: false, ui: calm() }; };
const NO_TARGETS: readonly Target[] = [];
/** Where the focus goes when a view goes back to the form: the control that opened it (the question before leaving has none: the first field). */
const RETURNS = { remove: 'remove-open', discard: 'source' } as const;

export interface PluginDialogProps {
  /** The id of the plugin in the registry's list. A plugin that is not there (taken away while the drawer was closing) draws nothing. */
  pluginId: string;
  open: boolean;
  onOpenChange(open: boolean): void;
  restoreFocusTo: React.RefObject<HTMLElement | null>;
}

export function PluginDialog({ pluginId, open, onOpenChange, restoreFocusTo }: PluginDialogProps) {
  const { snapshot, request } = useRegistry();
  const sync = useSync();
  const notify = useNotify();
  const ids = React.useId();
  const formId = `${ids}-form`;
  const targets = snapshot?.registry.targets ?? NO_TARGETS;
  const plugin = snapshot?.registry.plugins.find(p => p.id === pluginId) ?? null;
  // The plugin as last seen: the drawer keeps showing it while the registry no longer has it (it was removed here, or somewhere else), and says so.
  const seen = React.useRef<Plugin | null>(null);
  if (seen.current && seen.current.id !== pluginId) seen.current = null;
  if (plugin) seen.current = plugin;
  const shown = plugin ?? seen.current;
  const gone = plugin === null && shown !== null;

    const after = React.useRef<'removed' | 'review' | null>(null);

  // The form starts from the plugin each time the drawer opens (or another plugin is asked for), and is not made again when the registry changes while it is open: what the person typed is
  // theirs. A drawer that closes keeps what it showed until it is gone.
  const [held, setHeld] = React.useState<Session>(() => opened(pluginId, open, shown));
  let session = held;
  if (pluginId !== held.id || (open && !held.open) || (shown !== null && !held.known)) {
    session = opened(pluginId, open, shown);
    if (open) after.current = null;
  } else if (open !== held.open) session = { ...held, open };
  if (session !== held) setHeld(session);
  const { base, form, tried, ui } = session;
  const patchUi = (p: Partial<Ui>): void => setHeld(now => ({ ...now, ui: { ...now.ui, ...p } }));
  const change = (p: Partial<PluginForm>): void => setHeld(now => ({ ...now, form: nextForm(now.form, p) }));
  const dirty = changed(base, form);
  const problems = tried ? problemsOf(form) : {};

  const [working, setWorking] = React.useState<Working | null>(null);
  const busy = React.useRef(false);
  const live = React.useRef(true);
  React.useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  /** What the registry, the request and the sync state are now, for what runs after an `await`. */
  const latest = React.useRef({ snapshot, request, adopt: sync.adopt, openReview: sync.openReview, notify, plugin });
  latest.current = { snapshot, request, adopt: sync.adopt, openReview: sync.openReview, notify, plugin };

  /** One request of the drawer's at a time. A failure is the drawer's own line; `done` runs with what came back. */
  async function act<T>(what: Working, flow: () => Promise<T>, done: (value: T) => void): Promise<void> {
    if (busy.current) return;
    busy.current = true;
    setWorking(what);
    patchUi({ fault: null });
    try {
      const value = await flow();
      if (live.current) done(value);
    } catch (e) {
      if (live.current) patchUi({ fault: { text: message(e), saving: what === 'save' } });
    } finally {
      busy.current = false;
      if (live.current) setWorking(null);
    }
  }
  function back(): void {
    if (ui.view === 'form') return;
    const to = fieldId(ids, RETURNS[ui.view]);
    patchUi({ view: 'form', fault: null });
    requestAnimationFrame(() => document.getElementById(to)?.focus());
  }
  function leave(): void {
    if (busy.current) return;
    if (ui.view !== 'form') { back(); return; }
    if (dirty && !gone) { patchUi({ view: 'discard', fault: null }); return; }
    onOpenChange(false);
  }
  /** The actions under More work on the saved plugin: with changes in the form they say so, and do nothing. */
  function unsaved(): boolean {
    if (!dirty) return false;
    patchUi({ fault: { text: 'Save your changes first: this acts on the saved plugin.', saving: false }, more: true });
    return true;
  }

  function submit(event: React.FormEvent<HTMLFormElement>): void {
    event.preventDefault();
    setHeld(now => ({ ...now, tried: true }));
    if (busy.current || gone || !shown) return;
    const found = problemsOf(form);
    if (Object.keys(found).length) { focusProblem(ids, form, found); return; }
    if (!dirty) return;
    void act('save', async () => {
      const now = latest.current;
      const current = now.plugin ?? shown;
      return registryWrite(now.request, await revisionOf(now.request, now.snapshot), 'save_plugin', { plugin: editedPlugin(current, base, form, now.snapshot?.registry.targets ?? targets) });
    }, saved => { latest.current.adopt(saved); latest.current.notify('Saved.'); onOpenChange(false); });
  }
  function checkUpdates(): void {
    if (!shown || busy.current || sync.busy || sync.resolvingSources.includes(shown.id) || unsaved()) return;
    void sync.resolveOne(shown.id);
    onOpenChange(false);
  }
  function planReinstall(): void {
    if (!shown || unsaved()) return;
    // The review sheet is a window of its own: this drawer goes, and the plan (no request is made for it again) opens there. It is never the plan the note and the table read.
    // The reinstall of this plugin alone, on every harness it is on: no other change comes with it.
    void act('reinstall', () => latest.current.request<Plan>('plan', { reinstall: shown.id, plugin_id: shown.id }), plan => {
      after.current = 'review';
      onOpenChange(false);
      void latest.current.openReview({ plan, pluginId: shown.id });
    });
  }
  function remove(): void {
    if (!shown) return;
    void act('remove', async () => {
      const now = latest.current;
      return registryWrite(now.request, await revisionOf(now.request, now.snapshot), 'remove_plugin', { id: shown.id });
    }, saved => {
      after.current = 'removed';
      latest.current.adopt(saved);
      latest.current.notify(`${shown.name} removed from your list.`);
      onOpenChange(false);
    });
  }

  if (!shown) return null;
  const label = shortName(shown.name);
  const fault = ui.fault;
  const savedSource = form.source.trim() === shown.source;
  const sourceFailure = savedSource ? plugin?.source_error : undefined;
  let title: string, description: string, body: React.ReactNode, footer: React.ReactNode;
  if (ui.view === 'remove') {
    description = 'Installed copies stay in place. Mukade will stop updating this plugin.';
    title = `Remove ${label} from your list?`;
    body = <React.Fragment key="remove">{fault ? <RefusalLine>{fault.text}</RefusalLine> : null}</React.Fragment>;
    footer = (
      <React.Fragment key="remove">
        <Button variant="outline" autoFocus disabled={working !== null} onClick={back}>Cancel</Button>
        <Button variant="destructive" loading={working === 'remove'} loadingText="Removing…" onClick={remove}>Remove {label}</Button>
      </React.Fragment>
    );
  } else if (ui.view === 'discard') {
    title = `Discard changes to ${label}?`;
    description = DISCARD_NOTE;
    body = null;
    footer = <DiscardFooter key="discard" onKeep={back} onDiscard={() => onOpenChange(false)} />;
  } else {
    title = label;
    description = 'Choose the source, update policy and harnesses for this plugin.';
    body = gone ? <RefusalLine>This plugin is no longer in your list.</RefusalLine> : (
      <form key="form" id={formId} noValidate onSubmit={submit}><Column gap="lg">
        {sourceFailure && fault?.text !== sourceFailure ? <RefusalLine>{sourceFailure}</RefusalLine> : null}
        <PluginFields ids={ids} form={form} onChange={change} problems={problems} targets={targets} saved advanced={ui.advanced} onAdvanced={advanced => patchUi({ advanced })} />
        <Fold label="Other actions" open={ui.more} onToggle={() => patchUi({ more: !ui.more })}>
          {plugin ? <PluginTools key={plugin.id} plugin={plugin} busy={dirty || working !== null || sync.busy} /> : null}
          <Cluster gap="sm">
            <Button variant="outline" disabled={working !== null || sync.busy || sync.resolvingSources.includes(pluginId)} onClick={checkUpdates}><Icon name="refresh" />Check for updates</Button>
            <Button variant="outline" loading={working === 'reinstall'} loadingText="Planning…" disabled={working !== null && working !== 'reinstall'} onClick={planReinstall}>Plan a reinstall</Button>
            <Button id={fieldId(ids, 'remove-open')} variant="outline" disabled={working !== null} onClick={() => patchUi({ view: 'remove', fault: null })}><Icon name="delete" />Remove from my list</Button>
          </Cluster>
        </Fold>
        {fault ? (fault.saving ? <NotSaved text={fault.text} /> : <RefusalLine>{fault.text}</RefusalLine>) : null}
        {!dirty ? <Text as="p" variant="note">Nothing has changed yet.</Text> : null}
      </Column></form>
    );
    footer = gone ? <Button key="gone" variant="outline" onClick={() => onOpenChange(false)}>Close</Button> : (
      <React.Fragment key="form">
        <Button variant="outline" disabled={working !== null} onClick={leave}>Cancel</Button>
        <Button type="submit" form={formId} loading={working === 'save'} loadingText="Saving…" disabled={!dirty} disabledReason={dirty ? undefined : 'Nothing has changed yet'}>Save</Button>
      </React.Fragment>
    );
  }

  return (
    <Dialog
      drawer
      open={open}
      onOpenChange={next => { if (next) onOpenChange(true); else leave(); }}
      restoreFocusTo={restoreFocusTo}
      onCloseAutoFocus={event => {
        // A review opened in its place has the focus already.
        if (after.current === 'review') { event.preventDefault(); return; }
        // The row the drawer came from is gone with the plugin (removed here or somewhere else): the page takes the focus. Otherwise `restoreFocusTo` gives it back to the row.
        if (after.current === 'removed' || !restoreFocusTo.current?.isConnected) {
          event.preventDefault();
          focusContent();
        }
      }}
      title={title}
      description={description}
      footer={footer}
    >
      {body}
    </Dialog>
  );
}
