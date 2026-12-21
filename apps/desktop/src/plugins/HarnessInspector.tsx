import * as React from 'react';
import { Button, Cell, Checkbox, Cluster, Column, Heading, Icon, Input, Select, Split, Text } from '@acaprino/sigrid/primitives';
import { Dialog, FormField, Note, SettingRow } from '@acaprino/sigrid/components';
import { OverlayInspector } from './OverlayInspector.tsx';
import type { InstalledPlugin, Snapshot, Target } from './types.ts';
import { adoptionRow, currentPlan, filesMissing, harnessNames, harnessState, inList, replacementFor, stamp } from './model.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from './registry.tsx';
import { message, plainPath, plural } from './format.ts';
import { NotSaved, RefusalLine } from './errors.tsx';
import { registryWrite } from './registryWrite.ts';
import { NO_FOLDER, added, listable, useAddToList } from './Unlisted.tsx';
import { useSync } from './useSync.tsx';

// ---------- the form of a harness, which Add harness shares ----------
/** The fields the inspector and Add harness both ask for. */
export interface HarnessValues { name: string; harness: string; root: string; executable: string }
export type HarnessProblems = Partial<Record<'name' | 'root' | 'executable', string>>;
/** The fields that can be wrong, in the order of the form: the first wrong one takes the focus. */
const ORDER = ['name', 'root', 'executable'] as const;
const KINDS = Object.entries(harnessNames).map(([value, label]) => ({ value, label }));
/** Where the configuration folder of a harness is, for the harnesses whose folder is not the obvious one: said for the harness chosen, never as a list of the others. */
const ROOT_HELP: Readonly<Record<string, string>> = {
  opencode: 'The folder of opencode.json.',
  pi: 'The folder of settings.json.',
  antigravity: 'The .gemini\\config folder of your user folder.',
};
const rootHelp = (harness: string): string => `Where the harness keeps its settings.${Object.hasOwn(ROOT_HELP, harness) ? ` ${ROOT_HELP[harness]}` : ''}`;

/** What is wrong with a harness the form describes, in the old window's words, in the order of the form. */
export function harnessProblems(values: HarnessValues): HarnessProblems {
  const problems: HarnessProblems = {};
  const root = values.root.trim();
  if (!values.name.trim()) problems.name = 'Give the harness a name.';
  if (!root) problems.root = 'Enter the configuration folder.';
  else if (!/^([A-Za-z]:[\\/]|[\\/~])/.test(root)) problems.root = 'Enter the full path of the folder, such as C:\\Users\\you\\.codex.';
  if (!values.executable.trim()) problems.executable = 'Enter the command or full path of the executable.';
  return problems;
}

export type FieldRefs = Record<(typeof ORDER)[number], React.RefObject<HTMLInputElement | null>>;
/** The fields' own elements, to give the focus to the first wrong one. */
export function useFieldRefs(): FieldRefs {
  const name = React.useRef<HTMLInputElement>(null), root = React.useRef<HTMLInputElement>(null), executable = React.useRef<HTMLInputElement>(null);
  return React.useMemo(() => ({ name, root, executable }), [name, root, executable]);
}
/** Gives the focus to the first field with a problem, in the order of the form. False when there is none. */
export function focusFirst(problems: HarnessProblems, refs: FieldRefs): boolean {
  const first = ORDER.find(key => problems[key]);
  if (!first) return false;
  refs[first].current?.focus();
  return true;
}

/** Name, harness, configuration folder and executable. `problems` are those to show now (the caller decides when: after a first try to save). */
export function HarnessFields({ values, problems, refs, onChange }: { values: HarnessValues; problems: HarnessProblems; refs: FieldRefs; onChange(patch: Partial<HarnessValues>): void }) {
  return (
    <>
      <FormField label="Name" required error={problems.name}>
        <Input ref={refs.name} name="name" autoComplete="off" value={values.name} onChange={e => onChange({ name: e.currentTarget.value })} />
      </FormField>
      <FormField label="Harness">
        <Select options={KINDS} value={values.harness} onValueChange={harness => onChange({ harness })} />
      </FormField>
      <FormField label="Configuration folder" required help={rootHelp(values.harness)} error={problems.root}>
        <Input ref={refs.root} name="root" mono autoComplete="off" spellCheck={false} value={values.root} onChange={e => onChange({ root: e.currentTarget.value })} />
      </FormField>
      <FormField label="Executable" required error={problems.executable}>
        <Input ref={refs.executable} name="executable" mono autoComplete="off" spellCheck={false} value={values.executable} onChange={e => onChange({ executable: e.currentTarget.value })} />
      </FormField>
    </>
  );
}

// ---------- the inspector ----------
interface Form extends HarnessValues { enabled: boolean }
const formOf = (t: Target): Form => ({ name: t.name, harness: t.harness, root: plainPath(t.root), executable: t.executable, enabled: t.enabled });
const same = (a: unknown, b: unknown): boolean => (typeof a === 'string' && typeof b === 'string' ? a.trim() === b.trim() : a === b);
/** Whether the person changed something: a field they edited that differs from the registry now (typing a value back to what it was is no change). */
const dirtyOf = (edits: Partial<Form>, target: Target | undefined): boolean => {
  if (!target) return false;
  const base = formOf(target);
  return (Object.keys(edits) as (keyof Form)[]).some(key => !same(edits[key], base[key]));
};

/** Why Save is off in a form that holds what is saved already. */
export const NOTHING_CHANGED = 'Nothing has changed yet';

type Confirm = 'discard' | 'stop' | null;
interface Session { open: boolean; id: string; edits: Partial<Form>; tried: boolean; declined: string | null; confirm: Confirm; saveError: string | null; listError: string | null; listNote: string | null; stopError: string | null }
const fresh = (open: boolean, id: string): Session => ({ open, id, edits: {}, tried: false, declined: null, confirm: null, saveError: null, listError: null, listNote: null, stopError: null });

export interface HarnessInspectorProps {
  /** The harness shown: the `id` of a target of the registry. */
  targetId: string;
  open: boolean;
  onOpenChange(open: boolean): void;
}

/** A checkbox with its label and a sentence under it that says what it does (the checkbox waits for Save). */
function CheckRow({ id, label, help, checked, onChange }: { id: string; label: string; help: string; checked: boolean; onChange(next: boolean): void }) {
  return (
    <Cluster gap="md" align="start" wrap={false}>
      <Checkbox id={id} aria-describedby={`${id}-help`} checked={checked} onCheckedChange={next => onChange(next === true)} />
      <Column gap="xs">
        <label htmlFor={id}><Text variant="strong">{label}</Text></label>
        <Text variant="note" id={`${id}-help`}>{help}</Text>
      </Column>
    </Cluster>
  );
}

/** What a harness holds, as the snapshot's inventory says it: in the list or not, and a way to add what is not. */
function InstalledHere({ snapshot, target, adding, error, note, noteRef, onAdd }: { snapshot: Snapshot; target: Target; adding: string | null; error: string | null; note: string | null; noteRef: React.RefObject<HTMLParagraphElement | null>; onAdd(installed: InstalledPlugin): void }) {
  const { plan } = useSync();
  const checked = currentPlan(snapshot, plan);
  const inventory = snapshot.inventory.find(i => i.target_id === target.id);
  const plugins = inventory?.plugins ?? [];
  return (
    <Column as="section" aria-labelledby={`${target.id}-installed`}>
      <Heading size="small" id={`${target.id}-installed`}>Installed here</Heading>
      {inventory && !inventory.complete && inventory.error ? <RefusalLine>{inventory.error}</RefusalLine> : null}
      {inventory?.warnings?.length ? <Note tone="warning" announce={false} title={<Text>Read from the harness’s own files</Text>} items={inventory.warnings} /> : null}
      {plugins.length ? (
        <Column as="ul" gap="xs">
          {plugins.map(p => {
            const replacing = !!replacementFor(checked, target.id, p.id);
            const row = adoptionRow(snapshot, target, p, plan);
            const label = row ? "Adopt as " + row.name : "Add to my list";
            const listed = inList(snapshot, target, p), addable = !replacing && !listed && (row || listable(p)), key = `${target.id}:${p.id}`;
            const state = replacing ? 'Review replacement in Sync' : listed ? 'in your list' : 'not in your list';
            return (
              <li key={p.id}>
                <SettingRow
                  label={<Text variant="strong" truncate>{p.name}</Text>}
                  description={<Text pre>{`${p.version} · ${state}${filesMissing(p)}${replacing || listed || addable ? '' : `. ${NO_FOLDER}`}`}</Text>}
                  control={addable ? <Button variant="outline" size="sm" aria-label={label + " · " + p.name} loading={adding === key} loadingText="Adding…" disabled={adding !== null && adding !== key} onClick={() => onAdd(p)}><Icon name="plus" />{label}</Button> : undefined}
                />
              </li>
            );
          })}
        </Column>
      ) : <Text as="p" variant="note">No plugins installed here.</Text>}
      {error ? <RefusalLine>{error}</RefusalLine> : null}
      {note ? <p ref={noteRef} role="status" tabIndex={-1}><Text variant="note">{note}</Text></p> : null}
    </Column>
  );
}

import { NativeWorkflows } from './pages/sync/NativeWorkflows.tsx';
import { McpServer } from './pages/sync/McpServer.tsx';

export function HarnessInspector({ targetId, open, onOpenChange }: HarnessInspectorProps) {
  const { snapshot, request } = useRegistry();
  const sync = useSync();
  const { adopt } = sync;
  // The plan of this harness alone, asked for from here ("Sync N changes"): the button says it waits.
  const [asking, setAsking] = React.useState(false);
  const notify = useNotify();
  const { add, adding } = useAddToList();
  const formId = React.useId();
  const refs = useFieldRefs();
  const [held, setHeld] = React.useState<Session>(() => fresh(open, targetId));
  const [saving, setSaving] = React.useState(false);
  const [stopping, setStopping] = React.useState(false);
  const latest = React.useRef(snapshot);
  latest.current = snapshot;

  const find = (id: string): Target | undefined => snapshot?.registry.targets.find(t => t.id === id);
  // A new opening starts from the registry; so does another harness when the form has no changes. With changes the inspector stays on the harness it shows, and asks (`switching`).
  let session = held;
  if (open !== held.open || (open && targetId !== held.id && !dirtyOf(held.edits, find(held.id)))) {
    session = fresh(open, targetId);
    setHeld(session);
  }
  const target = find(session.id);
  const form: Form | null = target ? { ...formOf(target), ...session.edits } : null;
  const dirty = dirtyOf(session.edits, target);
  const switching = open && targetId !== session.id;
  const discarding = session.confirm === 'discard' || (switching && session.declined !== targetId);
  const patch = (next: Partial<Session>): void => setHeld(now => ({ ...now, ...next }));
  const edit = (values: Partial<Form>): void => setHeld(now => ({ ...now, edits: { ...now.edits, ...values } }));
  /** What is wrong with the form, shown from the first try to save on and kept up to date while the person types. */
  const shown: HarnessProblems = session.tried && form ? harnessProblems(form) : {};

  // The harness is gone (removed from here, from another window or by the worker): there is nothing to show, and the parent is told.
  React.useEffect(() => { if (open && snapshot && !target) onOpenChange(false); }, [open, snapshot, target, onOpenChange]);
  // On opening the keyboard goes to the name, and back to where it was when it closes (the header that opened it: a docked inspector only hides).
  const opener = React.useRef<HTMLElement | null>(null);
  const present = !!target;
  React.useEffect(() => {
    if (!session.open || !present) return;
    if (!opener.current && document.activeElement instanceof HTMLElement && document.activeElement !== document.body) opener.current = document.activeElement;
    let frames = 0, frame = 0;
    const tick = (): void => {
      const field = refs.name.current;
      if (field?.isConnected && field.getClientRects().length > 0) field.focus();
      else if (frames++ < 20) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [session.open, session.id, present, refs]);
  const was = React.useRef(session.open);
  React.useEffect(() => {
    if (was.current && !session.open && opener.current?.isConnected) opener.current.focus();
    if (!session.open) opener.current = null;
    was.current = session.open;
  }, [session.open]);

  /** Closes, or asks once when there are changes. A save, a removal, or a confirm already open holds it back. */
  function requestClose(): void {
    if (saving || stopping || session.confirm !== null) return;
    if (dirty) patch({ confirm: 'discard' });
    else onOpenChange(false);
  }
  function keepEditing(): void { patch(switching ? { confirm: null, declined: targetId } : { confirm: null }); }
  function discard(): void {
    if (session.confirm === 'discard') onOpenChange(false);
    else if (switching) setHeld(fresh(true, targetId));
  }
  // Escape closes the inspector from wherever the focus is inside it, its foot too (via Sheet's capture-phase closesOnEscape),
  // unless a menu/listbox/combobox or confirmation dialog is open over it.
  const closing = React.useRef(requestClose);
  closing.current = requestClose;
  const region = React.useRef<HTMLFormElement>(null);
  const note = React.useRef<HTMLParagraphElement>(null);
  function canCloseOnEscape(): boolean {
    if (saving || stopping || session.confirm !== null) return false;
    const active = document.activeElement;
    if (!(active instanceof Element)) return false;
    const inspector = region.current?.closest('[data-inspector-form]');
    if (!inspector || !inspector.contains(active)) return false;
    if (active.closest('[role="menu"], [role="listbox"], [role="combobox"][aria-expanded="true"]')) return false;
    return true;
  }

  async function save(): Promise<void> {
    patch({ tried: true });
    const registry = latest.current;
    if (saving || !target || !form || !registry || !dirty) return;
    if (focusFirst(harnessProblems(form), refs)) return;
    setSaving(true);
    patch({ saveError: null });
    try {
      const next: Target = { ...target, name: form.name.trim(), harness: form.harness, root: form.root.trim(), executable: form.executable.trim(), enabled: form.enabled };
      adopt(await registryWrite(request, registry.registry.revision, 'save_target', { target: next }));
      notify(`${next.name} saved.`);
      onOpenChange(false);
    } catch (e) { patch({ saveError: message(e) }); }
    finally { setSaving(false); }
  }

    async function stop(): Promise<void> {
    const registry = latest.current;
    if (stopping || !target || !registry) return;
    setStopping(true);
    patch({ stopError: null });
    let revision = registry.registry.revision, last: Snapshot | undefined, detached = 0;
    try {
      for (const p of registry.registry.plugins.filter(p => p.targets.includes(target.id))) {
        last = await registryWrite(request, revision, 'save_plugin', { plugin: { ...p, targets: p.targets.filter(id => id !== target.id) } });
        revision = last.registry.revision;
        detached++;
      }
      adopt(await registryWrite(request, revision, 'remove_target', { id: target.id }));
      notify(`Mukade no longer manages ${target.name}.`);
      onOpenChange(false);
    } catch (e) {
      if (last) adopt(last);
      patch({ stopError: `${detached ? `${plural(detached, 'plugin')} no longer ${detached === 1 ? 'lists' : 'list'} ${target.name}. ` : ''}${target.name} was not removed: ${message(e)}` });
    } finally { setStopping(false); }
  }

  async function addToList(installed: InstalledPlugin): Promise<void> {
    if (!target) return;
    patch({ listError: null, listNote: null });
    const result = await add(installed, target, true);
    if (!result) return;
    patch(result.error ? { listError: result.error } : { listNote: added(installed) });
    // The button that was pressed is gone with the line it was on: the keyboard goes to what says it was done.
    if (!result.error) requestAnimationFrame(() => note.current?.focus());
  }

  const times = target ? snapshot?.sync.targets[target.id] : undefined;
  // The changes waiting on this harness alone: they are synced from here, the table's columns only say how many.
  const state = target && snapshot ? harnessState(target, snapshot, sync.plan) : null;
  const changes = state?.kind === 'changes' ? state.count : 0;
  async function reviewHere(): Promise<void> {
    if (!target) return;
    setAsking(true);
    try { await sync.openReview({ targetId: target.id }); } finally { setAsking(false); }
  }
  return (
    <>
      <OverlayInspector
        title={target?.name ?? 'Harness'}
        open={open && !!target}
        closesOnEscape={canCloseOnEscape}
        // Close button and Escape call onOpenChange(false), deferred so a confirm dialog does not inherit the triggering event.
        onOpenChange={next => { if (!next) setTimeout(() => closing.current(), 0); }}
        footer={target ? (
          <Cell grow><Split gap="sm">
            <Button variant="outline" disabled={saving} onClick={() => patch({ confirm: 'stop', stopError: null })}>Stop managing</Button>
            <Cluster wrap={false}>
              <Button variant="outline" onClick={requestClose}>Cancel</Button>
              <Button variant="secondary" type="submit" form={formId} loading={saving} loadingText="Saving…" disabled={!dirty} disabledReason={dirty ? undefined : NOTHING_CHANGED}>Save</Button>
            </Cluster>
          </Split></Cell>
        ) : undefined}
      >
        {target && form && snapshot ? (
          <form ref={region} id={formId} noValidate onSubmit={event => { event.preventDefault(); void save(); }}><Column gap="lg">
            <Text as="p" variant="note">{`Checked ${stamp(times?.checked ?? null)} · last sync ${stamp(times?.synced ?? null)}`}</Text>
            {changes ? (
              <Cluster>
                <Button type="button" variant="outline" loading={asking} disabled={sync.busy && !asking} onClick={() => void reviewHere()}><Icon name="refresh" />Sync {plural(changes, 'change')}</Button>
              </Cluster>
            ) : null}
            <HarnessFields values={form} problems={shown} refs={refs} onChange={values => edit(values)} />
            <CheckRow id={`${formId}-enabled`} label="Keep this harness in sync" help="Switch off to pause: Mukade leaves it alone." checked={form.enabled} onChange={enabled => edit({ enabled })} />
            {['claude-code', 'codex'].includes(target.harness) ? <McpServer target={target} dirty={dirty} /> : null}
            <NativeWorkflows key={target.id} target={target} dirty={dirty} />
            <InstalledHere snapshot={snapshot} target={target} adding={adding} error={session.listError} note={session.listNote} noteRef={note} onAdd={installed => void addToList(installed)} />
            {session.saveError ? <NotSaved text={session.saveError} /> : null}
          </Column></form>
        ) : null}
      </OverlayInspector>
      <Dialog
        open={discarding}
        onOpenChange={next => { if (!next) keepEditing(); }}
        title={`Discard changes to ${target?.name ?? 'this harness'}?`}
        description="What you changed is not saved yet."
        footer={(
          <>
            <Button variant="outline" onClick={keepEditing}>Keep editing</Button>
            <Button variant="destructive" onClick={discard}>Discard changes</Button>
          </>
        )}
      />
      <Dialog
        open={session.confirm === 'stop'}
        onOpenChange={next => { if (!next && !stopping) patch({ confirm: null, stopError: null }); }}
        title={`Stop managing ${target?.name ?? 'this harness'}?`}
        description="Its plugins stay installed. Mukade only stops syncing it."
        footer={(
          <>
            <Button variant="outline" disabled={stopping} onClick={() => patch({ confirm: null, stopError: null })}>Cancel</Button>
            <Button variant="destructive" loading={stopping} loadingText="Stopping…" onClick={() => void stop()}>{`Stop managing ${target?.name ?? 'this harness'}`}</Button>
          </>
        )}
      >
        {session.stopError ? <RefusalLine>{session.stopError}</RefusalLine> : null}
      </Dialog>
    </>
  );
}
