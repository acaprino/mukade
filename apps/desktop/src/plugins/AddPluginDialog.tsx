import * as React from 'react';
import { Button, Cell, Column, Text } from '@acaprino/sigrid/primitives';
import { Dialog } from '@acaprino/sigrid/components';
import type { Plugin, Target } from './types.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from './registry.tsx';
import { message } from './format.ts';
import { NotSaved } from './errors.tsx';
import {
  BuildAvailability,
  DISCARD_NOTE,
  DiscardFooter,
  PluginFields,
  changed,
  fieldId,
  focusProblem,
  formOf,
  harnessList,
  newPlugin,
  nextForm,
  problemsOf,
  revisionOf,
} from './PluginDialog.tsx';
import type { PluginForm } from './PluginDialog.tsx';
import { registryWrite } from './registryWrite.ts';
import { useSync } from './useSync.tsx';

interface Session {
  open: boolean;
  id: string;
  base: PluginForm;
  form: PluginForm;
  tried: boolean;
  asking: boolean;
  advanced: boolean;
  fault: string | null;
}
const opened = (open: boolean): Session => {
  const form = formOf(null);
  return { open, id: crypto.randomUUID(), base: form, form, tried: false, asking: false, advanced: false, fault: null };
};
const NO_TARGETS: readonly Target[] = [];

interface SourceBuilds {
  harnesses: string[];
  plugins: string[];
  resolved?: Pick<Plugin, 'distributions' | 'resolved_source' | 'resolved_project' | 'upstream_revision' | 'upstream_version' | 'last_checked' | 'store_plugin' | 'selection' | 'pin_lock'>;
}

function addedNotice(plugin: Plugin): string {
  const variants = harnessList(plugin.distributions.map(d => d.harness));
  return `${plugin.name} added to your list.` + (variants ? ` Available for ${variants}.` : '');
}

export interface AddPluginDialogProps {
  project?: { source: string; name: string };
  open: boolean;
  onOpenChange(open: boolean): void;
}

export function AddPluginDialog({ open, onOpenChange, project }: AddPluginDialogProps) {
  const { snapshot, request } = useRegistry();
  const sync = useSync();
  const notify = useNotify();
  const ids = React.useId();
  const formId = `${ids}-form`;
  const targets = snapshot?.registry.targets ?? NO_TARGETS;

  const opener = React.useRef<HTMLElement | null>(null);
  const added = React.useRef<string | null>(null);

  // A drawer that opens is a new form, and what was typed in the last one is not kept; one that closes keeps what it showed until it is gone.
  const [held, setHeld] = React.useState<Session>(() => opened(open));
  let session = held;
  if (open && !held.open) {
    session = opened(true);
    if (project) session.form = { ...session.form, ...project, named: true };
    opener.current =
      document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
    added.current = null;
  } else if (open !== held.open) session = { ...held, open };
  if (session !== held) setHeld(session);
  const { id, base, form, tried, asking, advanced, fault } = session;
  const patch = (p: Partial<Session>): void => setHeld(now => ({ ...now, ...p }));
  const change = (p: Partial<PluginForm>): void => setHeld(now => ({ ...now, form: nextForm(now.form, p) }));
  const dirty = changed(base, form);
  const problems = tried ? problemsOf(form) : {};

  const [saving, setSaving] = React.useState(false);
  const busy = React.useRef(false);
  const live = React.useRef(true);
  React.useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  const [checked, setChecked] = React.useState<{ key: string; builds: SourceBuilds } | null>(null);
  const [checking, setChecking] = React.useState(false);
  const draft = newPlugin(id, form, targets);
  const sourceKey = JSON.stringify([id, draft.source, draft.store_plugin, draft.policy, draft.pinned_version]);
  const builds = checked?.key === sourceKey ? checked.builds : null;

  async function inspect(): Promise<SourceBuilds> {
    const result = await request<SourceBuilds>('inspect_plugin_source', { plugin: draft });
    setChecked({ key: sourceKey, builds: result });
    return result;
  }

  async function preview() {
    setChecking(true);
    patch({ fault: null });
    setChecked(null);
    try {
      await inspect();
    } catch (e) {
      patch({ fault: message(e) });
    } finally {
      setChecking(false);
    }
  }

  /** Every way out of the drawer: Escape, the close button, a press outside and Cancel. With changes it asks once; asked, it is Keep editing. */
  function leave(): void {
    if (busy.current) return;
    if (asking) {
      keep();
      return;
    }
    if (dirty) {
      patch({ asking: true, fault: null });
      return;
    }
    onOpenChange(false);
  }
  function keep(): void {
    patch({ asking: false });
    requestAnimationFrame(() => document.getElementById(fieldId(ids, 'source'))?.focus());
  }

  async function add(): Promise<void> {
    patch({ tried: true });
    if (busy.current || checking) return;
    const found = problemsOf(form);
    if (Object.keys(found).length) {
      focusProblem(ids, form, found);
      return;
    }
    busy.current = true;
    setSaving(true);
    patch({ fault: null });
    try {
      // A store with several entries needs a choice before any list write.
      // Reuse a preview only while its source, selected name and policy match.
      let plugin = draft;
      if (!draft.distributions.length) {
        const source = builds ?? (await inspect());
        if (!source.resolved) {
          patch({ fault: 'Choose one plugin from this store to add to your list.' });
          return;
        }
        plugin = { ...draft, ...source.resolved };
        if (plugin.store_plugin && !form.named) plugin.name = plugin.store_plugin;
      }
      const saved = await registryWrite(request, await revisionOf(request, snapshot), 'save_plugin', { plugin });
      added.current = plugin.name;
      sync.adopt(saved);
      notify(addedNotice(plugin));
      if (live.current) onOpenChange(false);
    } catch (e) {
      if (live.current) patch({ fault: message(e) });
    } finally {
      busy.current = false;
      if (live.current) setSaving(false);
    }
  }

  return (
    <Dialog
      drawer
      open={open}
      onOpenChange={next => {
        if (next) onOpenChange(true);
        else leave();
      }}
      // The focus goes back to the button this drawer was opened from. The drawer cannot tell it by itself: its Source field takes the focus as it mounts, before Sigrid's sheet records
      // what had the focus, so the sheet would give it back to a field that is gone.
      restoreFocusTo={opener}
      onCloseAutoFocus={event => {
        if (opener.current?.isConnected) return;
        // That button is gone when the list was empty (its empty state went with the first plugin): the focus goes to the row of the plugin that was added, else to the page.
        event.preventDefault();
        const name = added.current;
        const main = document.querySelector<HTMLElement>('[data-slot="app-shell-content"]');
        const row =
          name !== null && main
            ? Array.from(main.querySelectorAll<HTMLElement>('button')).find(b => b.textContent?.trim() === name)
            : undefined;
        (row ?? main)?.focus();
      }}
      title={asking ? 'Discard changes to the new plugin?' : 'Add a plugin'}
      description={
        asking ? DISCARD_NOTE : 'Choose a source and the harnesses you use. Mukade checks the source for a build for each harness.'
      }
      footer={
        asking ? (
          <DiscardFooter key="discard" onKeep={keep} onDiscard={() => onOpenChange(false)} />
        ) : (
          <React.Fragment key="form">
            <Button variant="outline" disabled={saving} onClick={leave}>
              Cancel
            </Button>
            <Button type="submit" form={formId} disabled={checking} loading={saving} loadingText="Adding…">
              Add plugin
            </Button>
          </React.Fragment>
        )
      }
    >
      {asking ? null : (
        <form
          key="form"
          id={formId}
          noValidate
          onSubmit={e => {
            e.preventDefault();
            void add();
          }}
        >
          <Column gap="lg">
            <PluginFields
              ids={ids}
              form={form}
              onChange={change}
              problems={problems}
              targets={targets}
              saved={false}
              advanced={advanced}
              onAdvanced={value => patch({ advanced: value })}
              sourcePreview={
                <Column gap="xs" aria-label="Source preview">
                  <Cell align="start">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      loading={checking}
                      loadingText="Checking…"
                      disabled={saving || !draft.source || (draft.policy === 'pinned' && !draft.pinned_version)}
                      onClick={() => void preview()}
                    >
                      Check source
                    </Button>
                  </Cell>
                  {builds?.plugins.length ? <Text variant="strong">Choose a plugin</Text> : null}
                  {builds?.plugins.map(name => (
                    <Cell key={name} align="start">
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        disabled={saving || name === draft.store_plugin}
                        onAction={() => {
                          change({ storePlugin: name });
                          patch({ fault: null });
                        }}
                      >
                        {name}
                      </Button>
                    </Cell>
                  ))}
                  {builds?.harnesses.length ? <BuildAvailability harnesses={builds.harnesses} /> : null}
                  {builds?.resolved && /^(npm|git):/.test(draft.source) ? (
                    <Text variant="note" mono pre>{builds.resolved.distributions[0]?.name} · {builds.resolved.upstream_version}</Text>
                  ) : null}
                </Column>
              }
            />
            {fault ? <NotSaved text={fault} /> : null}
          </Column>
        </form>
      )}
    </Dialog>
  );
}
