// Flags are catalog ids. A pin keeps the exact installation as well as a snapshot of the chosen flags.
import { useState } from 'react';
import { DescriptionList, Dialog, FormField, Note } from '@acaprino/sigrid/components';
import { Button, Checkbox, Cluster, Column, Input, Select, Spacer, Text } from '@acaprino/sigrid/primitives';
import { pinKeys, type LaunchFlag, type LaunchPreferences, type LaunchSpec, type PinKey } from '../quicklaunch.ts';

export function LaunchOptions({ spec, selected, defaults, changeFlags, saveDefaults, guide, close }: {
  spec: LaunchSpec; selected: LaunchFlag[]; defaults: string[]; changeFlags: (ids: string[]) => void;
  saveDefaults: () => boolean; guide: () => void; close: () => void;
}) {
  const [failed, setFailed] = useState(false);
  const flags = selected.map(flag => flag.id);
  const modes = spec.flags.filter(flag => flag.mode);
  const risk = selected.find(flag => flag.risk);
  const unchanged = flags.join() === defaults.join();
  return (
    <Dialog open title="Launch options" description={spec.name} onOpenChange={open => { if (!open) close(); }}
      footer={<>
        <Button variant="ghost" onClick={guide}>Flag guide</Button>
        <Spacer />
        <Button variant="outline" disabled={unchanged} onClick={() => setFailed(!saveDefaults())}>
          {unchanged && flags.length ? 'Saved defaults' : !unchanged && !flags.length ? 'Clear defaults' : 'Save as defaults'}
        </Button>
        <Button onClick={close}>Done</Button>
      </>}>
      <Column gap="md">
        {modes.length ? (
          <FormField label="Permissions">
            <Select value={selected.find(flag => flag.mode)?.id ?? 'native'}
              options={[{ value: 'native', label: 'Use CLI settings' }, ...modes.map(flag => ({
                value: flag.id, label: flag.args.join(' '), description: flag.label,
              }))]}
              onValueChange={id => changeFlags([...selected.filter(flag => !flag.mode).map(flag => flag.id), ...(id === 'native' ? [] : [id])])} />
          </FormField>
        ) : null}
        {spec.flags.filter(flag => !flag.mode).map(flag => (
          <Checkbox key={flag.id} checked={flags.includes(flag.id)} label={flag.args.join(' ') + ' · ' + flag.label}
            onCheckedChange={on => changeFlags(on ? [...flags, flag.id] : flags.filter(id => id !== flag.id))} />
        ))}
        <Text mono>{[...spec.command, ...selected.flatMap(flag => flag.args)].join(' ')}</Text>
        {risk ? <Note tone="warning" title={risk.label}>Use only in a trusted folder. Confirm each launch separately.</Note> : null}
        <Text variant="note">Defaults apply to every copy of {spec.name}. Pinned setups keep their own options.</Text>
        {failed ? <Note tone="error" title="Cannot save defaults in local storage. You can still launch with these options." /> : null}
      </Column>
    </Dialog>
  );
}

export function PinSetup({ pins, initial, name, cwd, command, target, save, close }: {
  pins: LaunchPreferences['pins']; initial: PinKey; name: string; cwd: string; command: string; target: string;
  save: (key: PinKey, label?: string) => boolean; close: () => void;
}) {
  const [key, setKey] = useState(initial);
  const [label, setLabel] = useState(name);
  const [failed, setFailed] = useState(false);
  const prior = pins?.[key];
  function update(value?: string) {
    if (save(key, value)) close();
    else setFailed(true);
  }
  return (
    <Dialog open title="Pin setup" onOpenChange={open => { if (!open) close(); }} footer={<>
      {prior ? <Button variant="ghost" onClick={() => update()}>Unpin {key}</Button> : null}
      <Spacer />
      <Button variant="outline" onClick={close}>Cancel</Button>
      <Button disabled={!cwd || !command || !label.trim()} onClick={() => update(label.trim())}>{prior ? 'Replace' : 'Pin'} {key}</Button>
    </>}>
      <Column gap="md">
        <FormField label="Shortcut">
          <Select value={key} onValueChange={value => setKey(value as PinKey)} options={pinKeys.map(slot => ({
            value: slot, label: slot + ' · ' + (pins?.[slot]?.label ?? 'Available'),
          }))} />
        </FormField>
        <FormField label="Setup name">
          <Input value={label} maxLength={48} onChange={event => setLabel(event.target.value)} />
        </FormField>
        <Cluster><Text mono>{target}</Text><Text mono>{cwd}</Text></Cluster>
        <Text mono>{command}</Text>
        <Text variant="note">Recall selects the folder, installation and options. Press Enter to launch.</Text>
        {prior ? <Text variant="note">Currently pinned to {key} · {prior.label} · {prior.target} · {prior.cwd}</Text> : null}
        {failed ? <Note tone="error" title="Cannot save quick access in local storage." /> : null}
      </Column>
    </Dialog>
  );
}

export function LaunchKeys({ close }: { close: () => void }) {
  return (
    <Dialog open title="Quick launch shortcuts" onOpenChange={open => { if (!open) close(); }}
      footer={<Button onClick={close}>Done</Button>}>
      <DescriptionList aria-label="Quick launch shortcuts" items={[
        { name: 'Ctrl+F', value: 'Focus search or paste an absolute path' },
        { name: '↑ ↓', value: 'Choose a project from search' },
        { name: '← →', value: 'Switch harness when search is empty' },
        { name: 'Alt+1–7', value: 'Select a harness by number' },
        { name: 'Hold Alt', value: 'Inspect the matrix from search' },
        { name: 'Ctrl+M', value: 'Switch between Focus and Matrix' },
        { name: 'Enter', value: 'Launch from search or a selected cell' },
        { name: 'Shift+Enter', value: 'Resume or review a hop from search' },
        { name: 'Ctrl+K', value: 'Actions for this project' },
        { name: 'Ctrl+P', value: 'Pin this folder, installation and options' },
        { name: 'F2–F4', value: 'Recall a pin or fill an empty slot' },
        { name: 'Esc', value: 'Clear the search filter or close a panel' },
      ]} />
    </Dialog>
  );
}
