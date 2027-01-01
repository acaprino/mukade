// One working folder, one verified CLI and a separate source session. Choosing never runs a command.
import { useEffect, useMemo, useRef, useState } from 'react';
import { ActionLauncher, fuzzyMatch, useCommands, type Command } from '@acaprino/sigrid/assemblies';
import { CopyButton, Dialog, FormField, Note, type ActionPair } from '@acaprino/sigrid/components';
import {
  Button, Cell, Cluster, Column, Icon, Kbd, Progress, Select, Spacer, Text, ToggleGroup, ToggleGroupItem,
} from '@acaprino/sigrid/primitives';
import { api, errorText } from '../api.ts';
import type { Controller, Dialog as DialogState } from '../controller.ts';
import {
  elapsed, initialCopy, launches, pinKeys, projectName, projectSessions, readLaunchPreferences, recentFolders, recentProjects,
  recordLaunch, runnable, saveLaunchPreferences, selectedFlags, sessionTarget, type LaunchSession, type PinKey,
} from '../quicklaunch.ts';
import { currentInstallation, pathKey, selectedRow } from '../state.ts';
import { useStore } from './hooks.ts';
import { LaunchKeys, LaunchOptions, PinSetup } from './launchoptions.tsx';
import { ChooseSession, Peek } from './launchsession.tsx';
import { HarnessMark } from './mark.tsx';

type Source = 'all' | 'harness' | 'path';
type Request = Extract<DialogState, { kind: 'quick-launch' }>;
type Panel = 'keys' | 'options' | 'peek' | 'sessions' | 'confirm' | PinKey;
const shortNames: Record<string, string> = {
  claude_code: 'Claude', codex: 'Codex', hermes: 'Hermes', deepseek_harness: 'DeepSeek', antigravity: 'Antigravity',
};
const shortName = (id: string) => shortNames[id] ?? launches.find(item => item.id === id)?.name ?? id;

export function QuickLaunch({ c, request }: { c: Controller; request: Request }) {
  const finder = c.finder;
  useStore(finder);
  useEffect(() => { void finder.show(); }, [finder]);
  const [saved, setSaved] = useState(readLaunchPreferences);
  const [target, setTarget] = useState(request.target);
  const [source, setSource] = useState<Source>(request.cwd ? 'path' : request.harness ? 'harness' : 'all');
  const [query, setQuery] = useState(request.cwd ?? '');
  const [folder, setFolder] = useState<string>();
  const [chosen, setChosen] = useState<{ path: string; session?: LaunchSession } | undefined>(() => {
    // Shift+S keeps the exact conversation, even if a newer one shares its folder.
    const store = currentInstallation(c.state);
    const row = selectedRow(c.state);
    if (!request.cwd || !store || row?.cwd !== request.cwd) return;
    const session = row.unreadable ? undefined : { store, id: row.id, title: row.title, at: Date.parse(row.updated ?? '') || 0 };
    return { path: request.cwd, session };
  });
  const [recalled, setRecalled] = useState<PinKey>();
  const [drafts, setDrafts] = useState<Record<string, string[]>>({});
  const [problem, setProblem] = useState('');
  const [busy, setBusy] = useState<'browse' | 'launch' | null>(null);
  const [panel, setPanel] = useState<Panel>();
  const form = useRef<HTMLFormElement>(null);
  const copies = useMemo(() => finder.records.filter(runnable), [finder.records]);
  const copy = initialCopy(copies, saved, request.harness, target);
  const spec = launches.find(entry => entry.id === copy?.harness);
  const stores = c.state.installations;
  const scope = source === 'harness' ? copy?.harness : undefined;
  const recent = useMemo(() => recentProjects(stores, saved.history, scope), [stores, saved.history, scope]);
  const manual = source === 'path' || !recent.size;
  const paths = useMemo(() => manual ? (query.trim() ? [query] : [])
    : [...recent.values()].map(visit => visit.cwd).filter(path => !query.trim() || fuzzyMatch(path, query.trim())), [manual, query, recent]);
  const cwd = folder ?? paths[0] ?? '';
  const shown = paths.includes(cwd);
  const defaults = spec ? saved.defaults[spec.id] ?? [] : [];
  const setup = recalled && saved.pins?.[recalled];
  const pinnedFlags = setup && setup.target === copy?.target && setup.harness === spec?.id && setup.cwd === cwd
    ? setup.flags : undefined;
  const selected = spec ? selectedFlags(spec, pinnedFlags ?? drafts[spec.id] ?? defaults) : [];
  const flags = selected.map(flag => flag.id);
  const risk = selected.find(flag => flag.risk);
  const command = spec ? [...spec.command, ...selected.flatMap(flag => flag.args)].join(' ') : '';
  const waiting = !copies.length && (finder.status === 'idle' || finder.status === 'loading');
  const ready = Boolean(spec && copy && cwd.trim()) && shown && !busy;
  const sessions = useMemo(() => new Map(paths.map(path => [path, projectSessions(stores, path)])), [stores, paths]);
  const readable = stores.filter(store => !store.error && store.count > 0);
  const latest = sessions.get(cwd) ?? [];
  const session = chosen?.path === cwd ? chosen.session : scope ? latest.find(row => row.store.harness === scope) : latest[0];
  const destination = copy && sessionTarget(stores, copy);
  const resume = session && destination?.key === session.store.key;
  const canContinue = Boolean(ready && session && destination && !c.state.job && (resume || (c.canWrite && destination.destination)));
  const continuation = resume ? 'Resume' : 'Hop to ' + (spec ? shortName(spec.id) : 'installation');
  const free = pinKeys.find(key => !saved.pins?.[key]) ?? 'F2';

  function searchField() { return form.current?.querySelector<HTMLInputElement>('input[type=search]'); }
  // Focus the first keystroke on the project after the dialog or the installation list mounts.
  const available = copies.length > 0;
  useEffect(() => {
    if (!available) return;
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        const field = searchField();
        if (field && field !== document.activeElement) { field.focus(); field.select(); }
      });
    });
    return () => cancelAnimationFrame(frame);
  }, [available, source]);

  function guide() {
    if (!spec) return;
    const page = spec.id === 'hermes' ? 'hermes-agent' : spec.id.replaceAll('_', '-');
    c.close();
    c.helpPage = 'usage/harnesses/' + page + '.md#quick-launch';
    c.helpCommand = undefined;
    c.openTopic?.(c.helpPage);
    if (c.state.view !== 'help') c.chooseView('help');
  }

  function edit(text: string) {
    setQuery(text);
    setFolder(undefined);
    setChosen(undefined);
    setProblem('');
    if (manual || /^(?:[a-z]:[\\/]|\\\\|\/)/i.test(text)) setSource('path');
  }
  // The dialog handles Escape on document capture. Consume it earlier only for a live filter.
  useEffect(() => {
    if (!query || manual || busy || panel) return;
    const field = searchField();
    if (!field) return;
    function clear(event: KeyboardEvent) {
      if (event.key !== 'Escape' || event.target !== field || event.isComposing || event.defaultPrevented) return;
      event.stopPropagation();
      event.preventDefault();
      setQuery('');
      setFolder(undefined);
      setChosen(undefined);
      setProblem('');
    }
    window.addEventListener('keydown', clear, true);
    return () => window.removeEventListener('keydown', clear, true);
  }, [query, manual, busy, panel, available]);
  function changeSource(next: Source, path = cwd) {
    setSource(next);
    setQuery(next === 'path' ? path : '');
    setFolder(undefined);
    setChosen(undefined);
    setProblem('');
  }
  function choose({ row, column }: ActionPair, axis: 'row' | 'column' | 'cell', exact?: string) {
    if (axis !== 'row') {
      const next = initialCopy(copies, saved, column, exact ?? (column === copy?.harness ? copy.target : undefined));
      if (!next) return;
      setTarget(next.target);
      if (scope && column !== scope && row) {
        // Changing destination keeps the project, even outside the new harness's own history.
        const listed = recentFolders(stores, saved.history).includes(row);
        changeSource(listed ? 'all' : 'path', row);
        if (listed) setFolder(row);
      }
    }
    if (axis !== 'column') setFolder(row);
    const candidates = sessions.get(row) ?? [];
    const picked = axis === 'column' ? session : axis === 'cell' || scope
      ? candidates.find(item => item.store.harness === column) : candidates[0];
    setChosen({ path: row, session: picked });
    setProblem('');
  }
  function saveDefaults() {
    if (!spec) return false;
    const next = { ...saved, defaults: { ...saved.defaults, [spec.id]: flags } };
    if (!saveLaunchPreferences(next)) return false;
    setSaved(next);
    return true;
  }
  function savePin(key: PinKey, label?: string) {
    const pins = { ...saved.pins };
    if (!label) delete pins[key];
    else if (ready && copy) pins[key] = { label, harness: copy.harness, target: copy.target, cwd, flags };
    else return false;
    const next = { ...saved, pins };
    if (!saveLaunchPreferences(next)) return false;
    setSaved(next);
    setProblem('');
    return true;
  }
  function recall(key: PinKey) {
    const pin = saved.pins?.[key];
    if (!pin) { setPanel(key); return; }
    if (!copies.some(item => item.target === pin.target && item.harness === pin.harness)) {
      setProblem(pin.label + ' · Installation unavailable. Replace or unpin this setup.');
      setPanel(key);
      return;
    }
    setTarget(pin.target);
    setRecalled(key);
    changeSource('path', pin.cwd);
  }

  async function browse() {
    setBusy('browse');
    try {
      const path = await api.pick('folder');
      if (path) changeSource('path', path);
    } catch (error) { setProblem(errorText(error)); }
    finally { setBusy(null); }
  }
  function continueSession() {
    if (!canContinue || !session || !destination) return;
    if (resume) {
      c.close();
      void c.resume(session.store.key, session.id);
    } else c.reviewHop(session.store.key, session.id, destination.key);
  }
  async function start(confirmed = false) {
    if (!ready || !copy || !spec) return;
    if (risk && !confirmed) { setPanel('confirm'); return; }
    setPanel(undefined);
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

  const appearance = useCommands().filter(item => item.id.startsWith('sigrid.scheme.'));
  const commands: Command[] = [
    { id: 'launch', label: 'Launch a new terminal', shortcut: 'Enter', disabled: !ready, icon: <Icon name="terminal" />, onSelect: () => void start() },
    { id: 'continue', label: continuation, shortcut: 'Shift Enter', disabled: !canContinue, icon: <Icon name={resume ? 'history' : 'branch'} />, onSelect: continueSession },
    { id: 'peek', icon: <Icon name="show" />, label: 'Peek at the last two turns', disabled: !session, onSelect: () => setPanel('peek') },
    { id: 'sessions', icon: <Icon name="threads" />, label: 'Choose a session', disabled: !shown || !readable.length, onSelect: () => setPanel('sessions') },
    { id: 'browse', icon: <Icon name="folder" />, label: 'Browse for a folder', onSelect: () => void browse() },
    { id: 'options', icon: <Icon name="sliders" />, label: 'Launch options and defaults', disabled: !spec, onSelect: () => setPanel('options') },
    { id: 'pin', icon: <Icon name="pin" />, label: 'Pin setup', shortcut: 'Ctrl P', disabled: !ready, onSelect: () => setPanel(free) },
    { id: 'guide', icon: <Icon name="help" />, label: 'Flag guide', disabled: !spec, onSelect: guide },
    { id: 'target', label: 'Switch harness', icon: <Icon name="layers" />, children: launches.map((item, index) => ({
      id: item.id, label: item.name, shortcut: 'Alt ' + (index + 1), checked: item.id === spec?.id,
      disabled: !copies.some(target => target.harness === item.id), icon: <HarnessMark harness={item.id} size="sm" />,
      onSelect: () => choose({ row, column: item.id }, 'column'),
    })) },
    { id: 'keys', label: 'Quick launch shortcuts', shortcut: 'F1', icon: <Icon name="keyboard" />, onSelect: () => setPanel('keys') },
  ];
  if (appearance.length) commands.push({
    id: 'appearance', label: 'Appearance', icon: <Icon name="sun" />,
    children: appearance.map(item => ({ id: item.id, label: item.label, checked: item.checked, icon: item.icon, onSelect: item.run })),
  });
  const closePanel = () => setPanel(undefined);
  const row = shown ? cwd : '';
  const column = spec?.id ?? '';
  const pin = pinKeys.find(key => key === panel);
  const options = spec && (
    <Cluster gap="sm">
      <Button variant="outline" size="sm" onClick={() => setPanel('options')} aria-label="Launch options" title={command}>
        <Icon name="sliders" />{!flags.length ? 'CLI settings' : flags.length === 1 && flags[0]!.length < 22
          ? selected[0]!.args.join(' ') : flags.length === 1 ? '1 launch option' : flags.length + ' launch options'}
      </Button>
      <Spacer />
      <Button size="sm" variant="ghost" disabled={!ready && !saved.pins} onClick={() => setPanel(free)}><Icon name="pin" />Pin setup</Button>
    </Cluster>
  );
  return (
    <Dialog open width="xl" title="Quick launch" onOpenChange={open => { if (!open && !busy && !panel) c.close(); }}>
      {waiting ? <Progress aria-label="Looking for installed harnesses" value={null} /> : !copies.length ? (
        <Note tone={finder.error ? 'error' : 'info'} title={finder.error ?? 'No runnable CLI found'}
          actions={<Button variant="outline" onClick={() => { c.close(); c.chooseView('harnesses'); void finder.refresh(); }}>Check harnesses</Button>}>
          Install a CLI or scan for a portable copy on the Harnesses page.
        </Note>
      ) : (
        <form ref={form} onSubmit={event => event.preventDefault()} onKeyDown={event => {
          if (busy || panel || event.defaultPrevented || event.nativeEvent.isComposing || event.shiftKey || event.altKey
            || !event.currentTarget.contains(event.target as Node)) return;
          const mod = event.ctrlKey || event.metaKey;
          const key = event.key.toLowerCase();
          if (mod && key === 'f') { searchField()?.focus(); searchField()?.select(); }
          else if (mod && key === 'p') { if (ready) setPanel(free); }
          else if (!mod && key === 'f1') setPanel('keys');
          else return;
          event.preventDefault();
          event.stopPropagation();
        }}>
          <Column gap="md">
            <ActionLauncher aria-label="Projects and harnesses" autoFocus disabled={!!busy}
              rowLabel="Working folder" columnLabel="Launch with · Alt + 1–7" query={query} onQueryChange={edit}
              placeholder={manual ? 'Full folder path' : 'Find project or paste path…'}
              empty={manual ? 'Enter a full path or browse.' : 'No match. Choose Path to enter a folder.'}
              value={{ row, column }} onValueChange={choose}
              rows={paths.map(path => ({
                id: path, label: projectName(path), description: path, icon: <Icon name="folder" />,
                meta: <Text variant="caption">{elapsed(recent.get(pathKey(path))?.at ?? 0)}</Text>,
              }))}
              columns={launches.map((item, index) => {
                const disabled = !copies.some(found => found.harness === item.id);
                return { id: item.id, digit: index + 1, label: shortName(item.id), disabled,
                  description: item.name + (disabled ? ' · Not installed' : ' · Alt+' + (index + 1)), icon: <HarnessMark harness={item.id} /> };
              })}
              cell={pair => {
                if (!copies.some(item => item.harness === pair.column)) return { label: 'Not installed', content: '–', disabled: true };
                const found = sessions.get(pair.row)?.find(item => item.store.harness === pair.column);
                return found ? { label: found.title || found.id, content: elapsed(found.at) || 'Resume' }
                  : { label: 'New session', content: <Icon name="plus" /> };
              }}
              filters={<Cluster gap="sm">
                <ToggleGroup aria-label="Folder source" value={source} onValueChange={(next: Source) => changeSource(next)}>
                  <ToggleGroupItem value="all">All recent</ToggleGroupItem>
                  <ToggleGroupItem value="harness" disabled={!copy}>This harness</ToggleGroupItem>
                  <ToggleGroupItem value="path">Path</ToggleGroupItem>
                </ToggleGroup>
                <Button variant="outline" loading={busy === 'browse'} loadingText="Choosing…" onClick={() => void browse()}>
                  <Icon name="folder" />Browse…
                </Button>
              </Cluster>}
              detail={<Column gap="sm">
                <FormField label="Installation">
                  <Select value={copy?.target ?? ''} placeholder="Choose another installation"
                    options={copies.map(item => ({
                      value: item.target, harness: item.harness,
                      label: item.display + (item.kind === 'portable' ? ' · ' + item.name : ' · System'),
                      description: item.executable?.path,
                    }))}
                    renderMark={item => <HarnessMark harness={item.harness} size="sm" />}
                    onValueChange={value => {
                      const next = copies.find(item => item.target === value);
                      if (next) choose({ row, column: next.harness }, 'column', value);
                    }} />
                </FormField>
                {options}
                {!spec && <Note tone="warning" title={`${launches.find(item => item.id === request.harness)?.name ?? 'This copy'} is unavailable. Choose an installed CLI.`} />}
                {risk && <Text tone="warning">Use only in a trusted folder · {risk.label}</Text>}
                {shown && <Cluster gap="sm">
                  {session ? <><HarnessMark harness={session.store.harness} size="sm" />
                    <Text variant="note">{session.store.label} · {elapsed(session.at)}</Text></> : <Text variant="note">New session</Text>}
                  <Spacer />
                  <Button size="sm" variant="ghost" disabled={!readable.length} onClick={() => setPanel('sessions')}><Icon name="history" />Sessions</Button>
                </Cluster>}
                {session && <>
                  <Text variant="strong" truncate>{session.title || session.id}</Text>
                  <Cluster gap="sm">
                    <Button disabled={!canContinue} variant="outline" size="sm" onClick={continueSession}>
                      <Icon name={resume ? 'history' : 'branch'} />{continuation}<Kbd>Shift Enter</Kbd>
                    </Button>
                    <Button variant="ghost" size="sm" onClick={() => setPanel('peek')}>Peek</Button>
                  </Cluster>
                  {!destination && <Text variant="note">No matching session store for this copy.</Text>}
                </>}
              </Column>}
              preview={<Cluster gap="sm">
                <Icon name="terminal" />
                <Cell grow><Column gap="xs">
                  <Text mono>{command}</Text>
                  {row && <Text variant="note" truncate>{row}</Text>}
                </Column></Cell>
                {command && <CopyButton value={command} size="sm" />}
              </Cluster>}
              primary={<Cluster gap="sm">
                <Button variant="ghost" onClick={() => c.close()}>Cancel</Button>
                <Button variant="default" disabled={!ready} loading={busy === 'launch'} loadingText="Opening…"
                  aria-label="Launch" title="Launch in a new terminal (Ctrl+Enter)" onClick={() => void start()}>
                  <Icon name="play" />Launch {shortName(column)}<Kbd>Enter</Kbd>
                </Button>
              </Cluster>}
              onActivate={(pair, alternate) => {
                if (pair.row === row && pair.column === column && !panel) {
                  if (alternate) continueSession(); else void start();
                }
              }}
              commands={commands}
              renderPreview={item => {
                const option = launches.find(entry => entry.id === item.id);
                const nextFlags = option && selectedFlags(option, drafts[option.id] ?? saved.defaults[option.id]);
                const line = option && nextFlags && option.id !== column
                  ? [...option.command, ...nextFlags.flatMap(flag => flag.args)].join(' ') : command;
                return <Column gap="xs">
                  <Text variant="strong">{item.label}</Text>
                  <Text mono>{row}</Text>
                  {['peek', 'sessions', 'continue'].includes(item.id)
                    ? <Text>{session ? session.store.label + ' · ' + (session.title || session.id) : 'No session selected'}</Text>
                    : <Text mono>{line}</Text>}
                </Column>;
              }}
              renderActions={(item, close) => <Cluster gap="sm">
                {item.id === 'continue' && session ? <Button variant="outline" onClick={() => { close(); setPanel('peek'); }}>Peek</Button>
                  : <Button variant="outline" disabled={!spec} onClick={() => { close(); setPanel('options'); }}>Launch options</Button>}
                {row && <CopyButton value={row} label="Copy path" showLabel />}
              </Cluster>}
              presets={pinKeys.map(key => {
                const setup = saved.pins?.[key];
                return { key, label: setup?.label ?? 'Pin setup', disabled: !setup && !ready, onSelect: () => recall(key),
                  icon: setup ? <HarnessMark harness={setup.harness} size="sm" /> : <Icon name="plus" />,
                  description: setup ? [setup.target, setup.cwd, ...setup.flags].join(' · ') : 'Pin these launch options' };
              })}
            />
            {problem && <Note tone="error" title={problem} />}
          </Column>
        </form>
      )}
      {panel === 'keys' && <LaunchKeys close={closePanel} />}
      {panel === 'options' && spec && <LaunchOptions spec={spec} selected={selected} defaults={defaults} guide={guide}
        changeFlags={ids => { setRecalled(undefined); setDrafts({ ...drafts, [spec.id]: ids }); setProblem(''); }} saveDefaults={saveDefaults} close={closePanel} />}
      {panel === 'peek' && session && <Peek session={session} close={closePanel} />}
      {panel === 'sessions' && <ChooseSession cwd={cwd} stores={readable}
        session={session} choose={value => { setChosen({ path: cwd, session: value }); closePanel(); }} close={closePanel} />}
      {pin && <PinSetup pins={saved.pins} initial={pin} name={projectName(cwd) + ' · ' + shortName(column)}
        cwd={row} command={command} target={copy?.target ?? ''} save={savePin} close={closePanel} />}
      {panel === 'confirm' && risk && (
        <Dialog open title="Confirm launch" onOpenChange={open => { if (!open) closePanel(); }}
          footer={<><Button variant="outline" onClick={closePanel}>Cancel</Button>
            <Button disabled={!ready} onClick={() => void start(true)}>Launch once</Button></>}>
          <Column gap="md">
            <Note tone="warning" title={risk.label}>Use only in a trusted folder. This confirmation applies to one launch.</Note>
            <Text mono>{copy?.target}</Text><Text mono>{cwd}</Text><Text mono>{command}</Text>
          </Column>
        </Dialog>
      )}
    </Dialog>
  );
}
