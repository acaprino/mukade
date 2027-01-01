// The launcher reads the selected store only on request. The grid itself uses listing metadata.
import { useEffect, useState } from 'react';
import { Dialog, FormField, Note } from '@acaprino/sigrid/components';
import { Button, Cluster, Column, Progress, Select, Text } from '@acaprino/sigrid/primitives';
import { api, errorText } from '../api.ts';
import { elapsed, type LaunchSession } from '../quicklaunch.ts';
import { pathKey } from '../state.ts';
import type { Installation, RowView } from '../types.ts';

export function Peek({ session, close }: { session: LaunchSession; close: () => void }) {
  const [lines, setLines] = useState<RowView[]>();
  const [error, setError] = useState('');
  useEffect(() => {
    let current = true;
    api.transcript(session.store.key, session.id, 2).then(result => {
      if (current) setLines(result.rows.filter(row => (row.role === 'user' || row.role === 'assistant') && row.text).slice(-4));
    }, reason => { if (current) setError(errorText(reason)); });
    return () => { current = false; };
  }, [session]);
  return (
    <Dialog open width="lg" title="Peek" description={session.title || session.id} onOpenChange={open => { if (!open) close(); }}>
      {error ? <Note tone="error" title={error} /> : !lines ? <Progress value={null} aria-label="Reading the last two turns" />
        : !lines.length ? <Text variant="muted">No messages in the last two turns.</Text> : (
          <Column gap="md">
            {lines.map(row => (
              <Column key={row.index} gap="xs">
                <Text variant="kicker">{row.role}</Text>
                <Text as="p" pre>{row.text.slice(0, 800)}{row.truncated || row.text.length > 800 ? '…' : ''}</Text>
              </Column>
            ))}
          </Column>
        )}
    </Dialog>
  );
}

export function ChooseSession({ cwd, stores, session, choose, close }: {
  cwd: string; stores: Installation[]; session?: LaunchSession; choose: (value: LaunchSession) => void; close: () => void;
}) {
  const [key, setKey] = useState(session?.store.key ?? stores[0]?.key);
  const [id, setId] = useState(session?.id);
  const [list, setList] = useState<LaunchSession[]>();
  const [error, setError] = useState('');
  const store = stores.find(item => item.key === key);
  useEffect(() => {
    if (!store) return;
    let current = true;
    api.sessions(store.key).then(rows => {
      if (!current) return;
      const matches = rows.filter(row => !row.unreadable && row.cwd && pathKey(row.cwd) === pathKey(cwd))
        .map(row => ({ store, id: row.id, title: row.title, at: Date.parse(row.updated ?? '') || 0 }))
        .sort((a, b) => b.at - a.at);
      setList(matches);
      setId(previous => matches.some(row => row.id === previous) ? previous : matches[0]?.id);
    }, reason => { if (current) setError(errorText(reason)); });
    return () => { current = false; };
  }, [store, cwd]);
  const selected = list?.find(row => row.id === id);
  return (
    <Dialog open width="lg" title="Sessions in this folder" description={cwd} onOpenChange={open => { if (!open) close(); }}
      footer={<Cluster><Button variant="outline" onClick={close}>Cancel</Button>
        <Button disabled={!selected} onClick={() => { if (selected) choose(selected); }}>Choose session</Button></Cluster>}>
      <Column gap="md">
        <FormField label="Session store">
          <Select value={key} options={stores.map(item => ({ value: item.key, label: item.label }))}
            onValueChange={value => {
              if (value !== key) { setKey(value); setId(undefined); setList(undefined); setError(''); }
            }} />
        </FormField>
        {error ? <Note tone="error" title={error} /> : !list ? <Progress value={null} aria-label="Loading sessions" />
          : !list.length ? <Text variant="muted">No readable sessions in this folder.</Text> : (
            <FormField label="Session">
              <Select value={id ?? ''} onValueChange={setId} options={list.map(row => ({
                value: row.id, label: row.title || row.id, description: [elapsed(row.at), row.id].filter(Boolean).join(' · '),
              }))} />
            </FormField>
          )}
      </Column>
    </Dialog>
  );
}
