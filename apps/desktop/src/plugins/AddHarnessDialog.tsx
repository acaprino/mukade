import * as React from 'react';
import { Button, Column, Heading, Icon, RadioGroup, RadioGroupItem, Separator, Split, Text } from '@acaprino/sigrid/primitives';
import { Dialog } from '@acaprino/sigrid/components';
import type { Discovered, Target } from './types.ts';
import { useNotify } from '@acaprino/imago';
import { useRegistry } from './registry.tsx';
import { message } from './format.ts';
import { NotSaved, RefusalLine } from './errors.tsx';
import { HarnessFields, focusFirst, harnessProblems, useFieldRefs } from './HarnessInspector.tsx';
import type { HarnessValues } from './HarnessInspector.tsx';
import { registryWrite } from './registryWrite.ts';
import { useSync } from './useSync.tsx';

export interface AddHarnessDialogProps {
  open: boolean;
  onOpenChange(open: boolean): void;
}

const keyOf = (d: Discovered): string => `${d.harness}|${d.config_root ?? ''}|${d.executable}`;
const flat = (path: string): string => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
/** The same folder, whatever the slashes, the case or a slash at the end. */
const samePath = (a: string, b: string): boolean => flat(a) === flat(b);

const BLANK: HarnessValues = { name: '', harness: 'codex', root: '', executable: '' };
/** One opening: which choice is made (`''` none, `hand`, or the key of a harness found), the fields, whether a save was tried and what the service refused. */
interface Session { open: boolean; pick: string; values: HarnessValues; tried: boolean; error: string | null }
const fresh = (open: boolean): Session => ({ open, pick: '', values: BLANK, tried: false, error: null });
interface Search { busy: boolean; found: Discovered[] | null; error: string | null }
const LOOKING: Search = { busy: true, found: null, error: null };

/** A harness to choose, with a line about it. */
function Choice({ id, value, label, disabled = false, children }: { id: string; value: string; label: string; disabled?: boolean; children: React.ReactNode }) {
  return (
    <Column gap="xs" title={disabled ? 'Plugin installation is not supported by this harness' : undefined}>
      <RadioGroupItem value={value} disabled={disabled} aria-describedby={`${id}-about`}>{label}</RadioGroupItem>
      <Text variant="note" pre id={`${id}-about`}>{children}</Text>
    </Column>
  );
}

export function AddHarnessDialog({ open, onOpenChange }: AddHarnessDialogProps) {
  const { snapshot, request } = useRegistry();
  const { adopt } = useSync();
  const notify = useNotify();
  const formId = React.useId();
  const refs = useFieldRefs();
  const [held, setHeld] = React.useState<Session>(() => fresh(open));
  const [search, setSearch] = React.useState<Search>(LOOKING);
  const [saving, setSaving] = React.useState(false);
  const latest = React.useRef(snapshot);
  latest.current = snapshot;
  // The form starts empty each time the dialog opens, and is not made again while it is open: what the person typed is theirs.
  let session = held;
  if (open !== held.open) {
    session = fresh(open);
    setHeld(session);
  }
  const patch = (next: Partial<Session>): void => setHeld(now => ({ ...now, ...next }));

  // The search: one at a time is the latest. An answer that arrives after the dialog closed, or after another search began, is dropped.
  const round = React.useRef(0);
  const look = React.useCallback(async (): Promise<void> => {
    const mine = ++round.current;
    setSearch(now => ({ busy: true, found: now.found, error: null }));
    try {
      const found = await request<Discovered[]>('discover');
      if (round.current === mine) setSearch({ busy: false, found: Array.isArray(found) ? found : [], error: null });
    } catch (e) {
      if (round.current === mine) setSearch(now => ({ busy: false, found: now.found, error: message(e) }));
    }
  }, [request]);
  React.useEffect(() => {
    if (open) { setSearch(LOOKING); void look(); }
    else round.current++;
  }, [open, look]);

  const targets = snapshot?.registry.targets ?? [];
  const offered = (search.found ?? []).filter(d => !targets.some(t => t.harness === d.harness && !!d.config_root && samePath(t.root, d.config_root)));
  const chosen = offered.find(d => keyOf(d) === session.pick);

  /** A harness found fills the fields in. By hand empties them, unless nothing was chosen yet: what was typed first is kept. */
  function choose(pick: string): void {
    const found = offered.find(d => keyOf(d) === pick);
    if (pick !== 'hand' && !found) return;
    patch({ pick, values: found ? { name: found.name, harness: found.harness, root: found.config_root ?? '', executable: found.executable } : session.pick === '' ? session.values : BLANK, tried: false, error: null });
  }

  // One harness found and nothing chosen or typed yet: it is the choice, already made (the person can still choose by hand). Two or more are theirs to choose between.
  const usable = offered, only = usable.length === 1 ? keyOf(usable[0]!) : null;
  const untouched = session.pick === '' && session.values === BLANK;
  React.useEffect(() => {
    if (open && !search.busy && only !== null && untouched) choose(only);
  }, [open, search.busy, only, untouched]);

  const shown = session.tried ? harnessProblems(session.values) : {};
  async function save(): Promise<void> {
    patch({ tried: true });
    const registry = latest.current;
    if (saving || !registry) return;
    if (focusFirst(harnessProblems(session.values), refs)) return;
    setSaving(true);
    patch({ error: null });
    try {
      const { name, harness, root, executable } = session.values;
      const target: Target = { id: crypto.randomUUID(), harness, name: name.trim(), root: root.trim(), executable: executable.trim(), enabled: true };
      adopt(await registryWrite(request, registry.registry.revision, 'save_target', { target }));
      notify(`${target.name} saved.`);
      onOpenChange(false);
    } catch (e) { patch({ error: message(e) }); }
    finally { setSaving(false); }
  }

  return (
    <Dialog
      drawer
      open={open}
      onOpenChange={next => { if (!next && saving) return; onOpenChange(next); }}
      title="Add a harness"
      description="Choose a profile for plugin sync. Select its plugins from your list."
      footer={(
        <>
          <Button variant="outline" disabled={saving} onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button type="submit" form={formId} loading={saving} loadingText="Adding…">Add harness</Button>
        </>
      )}
    >
      <form id={formId} noValidate onSubmit={event => { event.preventDefault(); void save(); }}>
        <Column gap="lg">
          <Column gap="md">
            <Split>
              <Heading size="small">Found on this computer</Heading>
              <Button variant="outline" size="sm" loading={search.busy} loadingText="Looking…" onClick={() => void look()}><Icon name="refresh" />Search again</Button>
            </Split>
            {search.error ? <RefusalLine>{`Harness detection failed: ${search.error}`}</RefusalLine> : null}
            {search.busy && !offered.length ? <Text as="p" variant="note" role="status">Looking for harnesses…</Text> : null}
            {!search.busy && !search.error && !offered.length ? <Text as="p" variant="note" role="status">No other harness found on this computer</Text> : null}
            <RadioGroup aria-label="Harness to add" value={session.pick} onValueChange={choose}>
              {offered.map((d, i) => (
                <Choice key={keyOf(d)} id={`${formId}-found-${i}`} value={keyOf(d)} label={d.name}>
                  <Text mono>{[d.version, d.config_root ?? 'no configuration folder found', d.executable].filter(Boolean).join(' · ')}</Text>
                </Choice>
              ))}
              <Choice id={`${formId}-hand`} value="hand" label="Another harness, by hand">For one Mukade did not find, or one installed somewhere else.</Choice>
            </RadioGroup>
          </Column>
          <Separator decorative />
          <Column gap="md">
            <Heading size="small">Harness details</Heading>
            <Text as="p" variant="note">{chosen?.config_root ? 'Mukade filled in the folder where this harness keeps its plugin configuration by default. Change it for a custom installation.' : 'Tell Mukade where this harness keeps its plugin configuration.'}</Text>
            <HarnessFields values={session.values} problems={shown} refs={refs} onChange={values => setHeld(now => ({ ...now, values: { ...now.values, ...values } }))} />
          </Column>
          {session.error ? <NotSaved text={session.error} /> : null}
        </Column>
      </form>
    </Dialog>
  );
}
