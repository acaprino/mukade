import * as React from 'react';
import { Button, Checkbox, Cluster, Column, Icon, Input, Select, Text, TextList } from '@acaprino/sigrid/primitives';
import { Dialog, DescriptionList, FormField, Note, ItemList, ItemRow, Empty } from '@acaprino/sigrid/components';
import { api, errorText } from '../api.ts';
import { formatSize, type InstallationRecord } from '../finder.ts';
import { runnable } from '../quicklaunch.ts';
import { actionsFor, installMethods, labels, requestFor, type Action, type Entry, type Operation, type Review } from '../maintenance.ts';
import { useController } from './hooks.ts';
import { useRegistry } from '../plugins/registry.tsx';
import { useSync } from '../plugins/useSync.tsx';
import type { Snapshot } from '../plugins/types.ts';

export function Maintenance({ item }: { item: InstallationRecord }) {
  const c = useController();
  const registry = useRegistry();
  const sync = useSync();
  const methods = installMethods(item.harness, c.finder.startup?.identity.target.includes('windows') ?? false);
  const [method, setMethod] = React.useState(methods[0]);
  const [action, setAction] = React.useState<Action | null>(null);
  const [version, setVersion] = React.useState('');
  const [deep, setDeep] = React.useState(false);
  const deepId = React.useId();
  const [folder, setFolder] = React.useState('');
  const [review, setReview] = React.useState<{ request: Operation; result: Review } | null>(null);
  const [confirmation, setConfirmation] = React.useState('');
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const actions = actionsFor(item);
  const destructive = action === 'clean' || action === 'reset' || action === 'uninstall' || action === 'recover';
  const plan = review?.result.plan;
  const repeat = plan && (deep || action === 'reset' || action === 'recover' || (action === 'uninstall' && plan.folder))
    ? (action === 'uninstall' ? plan.folder : plan.home) : null;
  const pin = action && ['install', 'portable', 'update'].includes(action) && !['hermes', 'antigravity'].includes(item.harness);

  function choose(next: Action | null) {
    setError(null);
    setReview(null);
    setConfirmation('');
    setVersion('');
    setFolder('');
    setDeep(false);
    setAction(next);
  }

  async function submit() {
    if (!action || busy) return;
    let inventoryUpdated = false;
    setBusy(true);
    setError(null);
    try {
      if (!review) {
        const request = requestFor(item, action, method, version, folder);
        if (action === 'clean' && deep) request.deep = true;
        const result = await api.finderOperation(request);
        setReview({ request, result });
        return;
      }
      const result = await api.finderOperation({ ...review.request, confirm: review.result.id });
      if (!result.applied) throw new Error('The operation did not finish. Check the history.');
      if (action === 'portable' && result.plan.folder) {
        await c.addFolders([result.plan.folder]);
        inventoryUpdated = true;
      } else if (action === 'uninstall' && item.folder) {
        await c.forgetFolder(item.folder);
        inventoryUpdated = true;
      }
      choose(null);
      c.report(labels[action] + ' completed for ' + item.display + '.');
      try {
        const scanned = await registry.request<Snapshot>('scan');
        sync.adopt(scanned, { replan: false });
      } catch (e) {
        c.report('Plugin inventory could not be refreshed. ' + errorText(e), true);
      }
    } catch (e) {
      setError(errorText(e));
      setReview(null);
      setConfirmation('');
    } finally {
      try {
        if (review) await Promise.all([c.finder.refresh(), c.harnesses.refresh(), inventoryUpdated ? undefined : c.loadInventory(true)]);
      } finally {
        setBusy(false);
      }
    }
  }

  if (item.bundled || item.origin === 'mukade_sandbox' || item.marker_error) return null;
  return (
    <Column gap="sm">
      <Cluster gap="sm">
        {runnable(item) ? (
          <Button size="sm" variant="outline" onClick={() => c.open({ kind: 'quick-launch', target: item.target, harness: item.harness })}>Launch in…</Button>
        ) : null}
        {item.executable && !item.interrupted_operation ? (
          <Button size="sm" variant="outline" onAction={async () => {
            try { await api.finderRun(item.target); } catch (e) { c.report(errorText(e), true); }
          }}>Open terminal</Button>
        ) : null}
        {actions.map(choice => (
          <Button key={choice} size="sm" variant={choice === 'install' ? 'default' : 'outline'} disabled={busy}
            onClick={() => choose(choice)}>{labels[choice]}…</Button>
        ))}
      </Cluster>
      {item.method === 'unknown' && item.executable ? <Text variant="note">The original installer is unknown. Use it for program changes.</Text> : null}
      <Dialog
        open={action !== null}
        onOpenChange={open => { if (!open && !busy) choose(null); }}
        title={action ? labels[action] + ' · ' + item.display : 'Manage installation'}
        description={plan ? 'Review the affected files and commands before continuing.' : 'Preview the changes before applying them.'}
        footer={(
          <Cluster>
            <Button variant="outline" disabled={busy} onClick={() => choose(null)}>Cancel</Button>
            {review ? <Button variant="outline" disabled={busy} onClick={() => { setReview(null); setConfirmation(''); }}>Back</Button> : null}
            <Button variant={review && destructive ? 'destructive' : 'default'} loading={busy} loadingText={review ? 'Applying…' : 'Checking…'}
              disabled={busy || (action === 'portable' && !folder.trim()) || (!!repeat && confirmation !== repeat)}
              onAction={submit}>{review && action ? labels[action] + ' ' + item.display : 'Preview changes'}</Button>
          </Cluster>
        )}
      >
        <Column gap="md">
          {error ? <Note tone="error" title="Operation could not be completed">{error}</Note> : null}
          {plan ? (
            <>
              <DescriptionList aria-label="Planned installation changes" items={[
                { name: 'Method', value: plan.method },
                { name: 'Profile', value: plan.home, code: true, note: plan.source },
                plan.executable ? { name: 'Program', value: plan.executable, code: true } : null,
                plan.requested_version ? { name: 'Version', value: plan.requested_version } : null,
                plan.bytes ? { name: 'Selected for deletion', value: formatSize(plan.bytes) } : null,
              ]} />
              {plan.warnings.length ? <Note tone="warning" title="Before continuing" items={plan.warnings} /> : null}
              <TextList items={plan.steps} />
              {repeat ? <FormField required label="Type the full path to confirm" help={repeat}>
                <Input mono autoComplete="off" value={confirmation} onChange={e => setConfirmation(e.currentTarget.value)} />
              </FormField> : null}
            </>
          ) : (
            <>
              {action === 'install' ? <FormField label="Install with">
                <Select options={methods.map(value => ({ value, label: value }))} value={method} onValueChange={setMethod} />
              </FormField> : null}
              {action === 'portable' ? <FormField label="New folder" required help="Enter an absolute path to a new folder. Vago downloads and verifies Node.js on first use.">
                <Input mono value={folder} disabled={busy} autoComplete="off" onChange={e => setFolder(e.currentTarget.value)} />
              </FormField> : null}
              {pin ? <FormField label="Version" help="Leave empty for the latest release or enter an exact version.">
                <Input mono value={version} disabled={busy} placeholder={item.latest_version ?? 'Latest'} onChange={e => setVersion(e.currentTarget.value)} />
              </FormField> : null}
              {action === 'reset' ? <Note tone="warning" title="Reset permanently removes the profile">This includes sessions, settings and local sign-in data. The program stays installed.</Note> : null}
              {action === 'clean' ? <Text>Only verified disposable entries will be selected.</Text> : null}
              {action === 'clean' && item.harness === 'claude_code' ? (
                <Checkbox id={deepId} checked={deep} disabled={busy} onCheckedChange={on => setDeep(on === true)}
                  label="Also permanently remove saved plans, todos, backups and downloads" />
              ) : null}
              {action !== 'portable' && action !== 'install' ? <Text mono>{item.folder ?? item.executable?.path ?? item.home.path}</Text> : null}
            </>
          )}
        </Column>
      </Dialog>
    </Column>
  );
}

export function OperationHistory() {
  const [entries, setEntries] = React.useState<Entry[] | null>(null);
  const c = useController();
  return (
    <>
      <Button variant="ghost" size="icon-sm" aria-label="History" title="Installs, updates and removals made here" onAction={async () => {
        try { setEntries((await api.finderHistory()).entries); } catch (e) { c.report(errorText(e), true); }
      }}><Icon name="history" /></Button>
      <Dialog open={entries !== null} onOpenChange={open => { if (!open) setEntries(null); }} title="Harness history" drawer>
        {entries?.length ? (
          <ItemList aria-label="Recent maintenance">
            {entries.map((row, i) => <ItemRow key={i} plain wrapTitle wrapDescription title={row.action + ' · ' + row.target + ' · ' + row.state}
              meta={new Date(row.at).toLocaleString()} description={row.detail} />)}
          </ItemList>
        ) : <Empty title="No harness operations yet" />}
      </Dialog>
    </>
  );
}
