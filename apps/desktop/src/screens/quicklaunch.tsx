// Pick a real Vago copy, project folder and optional switches for a fresh terminal session.
import { useEffect, useId, useMemo, useState } from 'react';
import { Dialog, FormField, Note } from '@acaprino/sigrid/components';
import {
  Button, Cell, Checkbox, Cluster, Column, Combobox, Icon, Input, Progress, Select, Spacer, Text, ToggleGroup, ToggleGroupItem,
} from '@acaprino/sigrid/primitives';
import { api, errorText } from '../api.ts';
import type { Controller, Dialog as DialogState } from '../controller.ts';
import {
  initialCopy, launches, readLaunchPreferences, recentFolders, recordLaunch, runnable, saveLaunchPreferences, selectedFlags,
} from '../quicklaunch.ts';
import { useStore } from './hooks.ts';
import { HarnessMark } from './mark.tsx';

type Source = 'all' | 'harness' | 'path';
type Request = Extract<DialogState, { kind: 'quick-launch' }>;

export function QuickLaunch({ c, request }: { c: Controller; request: Request }) {
  const finder = c.finder;
  useStore(finder);
  useEffect(() => { void finder.show(); }, [finder]);
  const [saved, setSaved] = useState(readLaunchPreferences);
  const [target, setTarget] = useState(request.target);
  const [source, setSource] = useState<Source>(request.cwd ? 'path' : request.harness ? 'harness' : 'all');
  const [query, setQuery] = useState('');
  const [folder, setFolder] = useState(request.cwd);
  const [drafts, setDrafts] = useState<Record<string, string[]>>({});
  const [problem, setProblem] = useState('');
  const [busy, setBusy] = useState<'browse' | 'launch' | null>(null);
  const copies = useMemo(() => finder.records.filter(runnable), [finder.records]);
  const copy = initialCopy(copies, saved, request.harness, target);
  const spec = launches.find(entry => entry.id === copy?.harness);
  const scope = source === 'harness' ? copy?.harness : undefined;
  const recent = useMemo(() => recentFolders(c.state.installations, saved.history, scope), [c.state.installations, saved.history, scope]);
  const manual = source === 'path' || !recent.length;
  const cwd = folder ?? (manual ? '' : recent[0]);
  const matches = recent.filter(path => path.toLowerCase().includes(query.trim().toLowerCase()));
  const fieldKey = manual ? 'path' : scope ?? 'all';
  const defaults = spec ? saved.defaults[spec.id] ?? [] : [];
  const selected = spec ? selectedFlags(spec, drafts[spec.id] ?? defaults) : [];
  const flags = selected.map(flag => flag.id);
  const modes = spec?.flags.filter(flag => flag.mode) ?? [];
  const risk = selected.find(flag => flag.risk);
  const unchanged = flags.join() === defaults.join();
  const waiting = !copies.length && (finder.status === 'idle' || finder.status === 'loading');
  // Keep the selected value stable while typing. Clearing it on the first input
  // resets the combobox and swallows that keystroke.
  const ready = Boolean(spec && copy && cwd.trim()) && !busy && (manual || !query);

  // The dialog can first open on its loading state. Give the folder the first keystroke
  // as soon as its control exists, including when switching to a typed path.
  const folderId = useId();
  const hasCopy = !!copy;
  useEffect(() => {
    if (!hasCopy) return;
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        const field = document.getElementById(folderId);
        if (field instanceof HTMLInputElement) { field.focus(); field.select(); }
      });
    });
    return () => cancelAnimationFrame(frame);
  }, [hasCopy, folderId, fieldKey]);

  function guide() {
    if (!spec) return;
    const page = spec.id === 'hermes' ? 'hermes-agent' : spec.id.replaceAll('_', '-');
    c.close();
    c.helpPage = 'usage/harnesses/' + page + '.md#quick-launch';
    c.helpCommand = undefined;
    c.openTopic?.(c.helpPage);
    if (c.state.view !== 'help') c.chooseView('help');
  }

  function changeFlags(ids: string[]) {
    if (!spec) return;
    setDrafts({ ...drafts, [spec.id]: ids });
    setProblem('');
  }

  function saveDefaults() {
    if (!spec) return;
    const next = { ...saved, defaults: { ...saved.defaults, [spec.id]: flags } };
    if (!saveLaunchPreferences(next)) {
      setProblem('Cannot save defaults in local storage. You can still launch with these options.');
      return;
    }
    setSaved(next);
    setProblem('');
  }

  async function browse() {
    setBusy('browse');
    try {
      const path = await api.pick('folder');
      if (path) { setFolder(path); setSource('path'); setProblem(''); }
    } catch (error) { setProblem(errorText(error)); }
    finally { setBusy(null); }
  }

  async function start() {
    if (!ready || !copy || !spec) return;
    // Escape closes the list before the combobox restores its selected label.
    // Never open a previous project while a different path is still visible.
    const field = document.getElementById(folderId);
    if (!manual && field instanceof HTMLInputElement && field.value !== cwd) {
      setProblem('Choose a recent folder or use Path to enter a folder.');
      return;
    }
    setBusy('launch');
    setProblem('');
    try {
      await api.finderRun(copy.target, { harness: spec.id, cwd, flags });
    } catch (error) {
      setBusy(null);
      setProblem(errorText(error));
      return;
    }
    const kept = saveLaunchPreferences(recordLaunch(saved, copy, cwd));
    c.close();
    c.report(`Opened a terminal for ${spec.name} in ${cwd}.${kept ? '' : ' Could not save the recent folder.'}`, !kept);
  }

  return (
    <Dialog
      open width="lg" title="Quick launch"
      onOpenChange={open => { if (!open && !busy) c.close(); }}
      footer={(
        <>
          {spec ? <Button variant="ghost" disabled={!!busy} onClick={guide}>Flag guide</Button> : null}
          <Spacer />
          <Button variant="outline" disabled={!!busy} onClick={() => c.close()}>Cancel</Button>
          <Button variant="default" disabled={!ready} loading={busy === 'launch'} loadingText="Opening…"
            title="Launch in a new terminal (Ctrl+Enter)" onClick={() => void start()}>Launch</Button>
        </>
      )}
    >
      {waiting ? <Progress aria-label="Looking for installed harnesses" value={null} /> : !copies.length ? (
        <Note tone={finder.error ? 'error' : 'info'} title={finder.error ?? 'No runnable CLI found'}
          actions={<Button variant="outline" onClick={() => { c.close(); c.chooseView('harnesses'); void finder.refresh(); }}>Check harnesses</Button>}>
          Install a CLI or scan for a portable copy on the Harnesses page.
        </Note>
      ) : (
        <form onSubmit={event => event.preventDefault()} onKeyDown={event => {
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.nativeEvent.isComposing
            && !event.defaultPrevented && (event.target as HTMLElement).getAttribute('aria-expanded') !== 'true') {
            event.preventDefault();
            void start();
          }
        }}>
          <Column gap="lg">
            <FormField label="Installation">
              <Select
                disabled={!!busy} value={copy?.target ?? ''} placeholder="Choose another installation"
                options={copies.map(item => ({
                  value: item.target, harness: item.harness,
                  label: item.display + (item.kind === 'portable' ? ' · ' + item.name : ' · System'),
                  description: item.executable?.path,
                }))}
                renderMark={item => <HarnessMark harness={item.harness} size="sm" />}
                onValueChange={value => {
                  setTarget(value);
                  if (source === 'harness' && copies.find(item => item.target === value)?.harness !== copy?.harness) setFolder(undefined);
                  setQuery('');
                  setProblem('');
                }}
              />
            </FormField>
            {!spec ? <Note tone="warning" title={`${launches.find(item => item.id === request.harness)?.name ?? 'This copy'} is unavailable. Choose an installed CLI.`} /> : (
              <>
                <Column gap="sm">
                  <Cluster gap="sm">
                    <ToggleGroup aria-label="Folder source" value={source} onValueChange={(next: Source) => {
                      setFolder(next === 'path' ? cwd : undefined);
                      setQuery('');
                      setSource(next);
                      setProblem('');
                    }}>
                      <ToggleGroupItem disabled={!!busy} value="all">All recent</ToggleGroupItem>
                      <ToggleGroupItem disabled={!!busy} value="harness">This harness</ToggleGroupItem>
                      <ToggleGroupItem disabled={!!busy} value="path">Path</ToggleGroupItem>
                    </ToggleGroup>
                    <Spacer />
                    <Button disabled={!!busy} variant="outline" loading={busy === 'browse'} loadingText="Choosing…" onClick={() => void browse()}>
                      <Icon name="folder" />Browse…
                    </Button>
                  </Cluster>
                  <FormField id={folderId} label="Working folder" help={manual && source !== 'path' ? 'No recent folders here. Enter a full path or browse.' : undefined}>
                    {manual
                      ? <Input disabled={!!busy} value={cwd} placeholder="Full folder path" onChange={event => { setFolder(event.target.value); setSource('path'); setProblem(''); }} />
                      : <Combobox key={fieldKey} disabled={!!busy} value={cwd || null} onQuery={setQuery} options={matches.map(path => ({ value: path, label: path }))}
                          emptyText="No match. Choose Path to enter a folder." placeholder="Search recent folders" onValueChange={value => { setFolder(value ?? ''); setProblem(''); }} />}
                  </FormField>
                </Column>
                <Column gap="sm">
                  {modes.length ? (
                    <FormField label="Permissions">
                      <Select disabled={!!busy} value={selected.find(flag => flag.mode)?.id ?? 'native'}
                        options={[{ value: 'native', label: 'Use CLI settings' }, ...modes.map(flag => ({
                          value: flag.id, label: flag.args.join(' '), description: flag.label,
                        }))]}
                        onValueChange={id => changeFlags([...selected.filter(flag => !flag.mode).map(flag => flag.id), ...(id === 'native' ? [] : [id])])} />
                    </FormField>
                  ) : null}
                  {spec.flags.filter(flag => !flag.mode).map(flag => (
                    <Checkbox key={flag.id} disabled={!!busy} checked={flags.includes(flag.id)}
                      label={flag.args.join(' ') + ' · ' + flag.label}
                      onCheckedChange={on => changeFlags(on ? [...flags, flag.id] : flags.filter(id => id !== flag.id))} />
                  ))}
                  {risk ? <Note tone="warning" title={risk.label}>Use only in a trusted folder. Saved defaults apply to every copy of {spec.name}.</Note> : null}
                  <Cluster gap="sm">
                    <Cell grow><Text mono>{[...spec.command, ...selected.flatMap(flag => flag.args)].join(' ')}</Text></Cell>
                    <Button variant="outline" size="sm" disabled={!!busy || unchanged} onClick={saveDefaults}>
                      {unchanged && flags.length ? 'Saved defaults' : !unchanged && !flags.length ? 'Clear defaults' : 'Save as defaults'}
                    </Button>
                  </Cluster>
                </Column>
              </>
            )}
            {problem ? <Note tone="error" title={problem} /> : null}
          </Column>
        </form>
      )}
    </Dialog>
  );
}
