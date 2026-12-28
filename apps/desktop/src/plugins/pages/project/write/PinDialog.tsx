import * as React from 'react';
import { Badge, Button, Checkbox, Cluster, Column, Icon, Input, Text } from '@acaprino/sigrid/primitives';
import { DescriptionList, Dialog, FormField } from '@acaprino/sigrid/components';
import type { ProjectUpdate, ProjectUpdates } from '../../../types.ts';
import { useRegistry } from '../../../registry.tsx';
import { message } from '../../../format.ts';
import { pinnedOf } from '../data.ts';
import { CHANGED, MOVE_FROZEN_HELP, MOVE_TO_HELP, moveTarget, operationWords } from './jobs.ts';
import { RefusalLine } from '../../../errors.tsx';
import { RunFields, RunFooter, RunFormBody, projectName, useRunForm } from './HarmonizeDialog.tsx';
import type { ChangeDialogProps } from './HarmonizeDialog.tsx';

/** One input of the project: its pin moved (`move_pin`), or the input removed (`remove_input`, `remove`, an AI run). Moving a pin starts from what the upstreams say: the dialog
 * reads how every pin stands as it opens (`project_updates`, read-only, for the file the page shows; "Check for updates" reads it again), and a newer release it reports fills
 * the field; the person may type another release or commit, or leave it empty for the newest one. The other inputs that are behind are offered to move in the same run: the ones the
 * build refuses at their old pin (a latest commit that moved, a tag that moved) are ticked and cannot be left out, since a run without them could not be saved; a release that is only
 * behind is the person's choice. The runtime moves with no AI run each pin whose read files are the same at the new commit. An input frozen at a reviewed commit follows nothing: it
 * moves only to a commit that is named, so its field cannot be left empty, and the check fills it with the latest commit of its upstream when that is another one. Removing asks first,
 * with the focus on Cancel: what only this input brought leaves the project. The Inputs panel offers no Remove for the only input, as the runtime refuses it. */
export interface PinDialogProps extends ChangeDialogProps {
  /** The id of the input. */
  input: string;
  /** Remove the input, rather than move its pin. */
  remove: boolean;
}

/** How a pin stands against its upstream, in the words of the page. */
export function updateLine(u: ProjectUpdate): string {
  switch (u.status) {
    case 'behind': return u.upstream ? `${u.upstream} available` : 'A newer version is available';
    case 'current': return 'Up to date';
    case 'frozen': return 'Frozen';
    case 'drifted': return 'Pin moved upstream';
    default: return u.note || 'Not checked';
  }
}

type Check = { busy: boolean; update: ProjectUpdate | null; others: ProjectUpdate[]; error: string | null };
const IDLE: Check = { busy: false, update: null, others: [], error: null };
/** An input the build refuses at its pin: one that follows its upstream's latest commit and is behind it, or one whose release tag moved. */
export const mustMove = (u: ProjectUpdate): boolean => (u.status === 'behind' && u.pin === 'head') || u.status === 'drifted';
/** An input a Move pin can take along: behind, or one the build refuses. */
export const canMove = (u: ProjectUpdate): boolean => u.status === 'behind' || u.status === 'drifted';

export function PinDialog(props: PinDialogProps) {
  const { id, info, input, remove } = props;
  const { request } = useRegistry();
  const [to, setTo] = React.useState('');
  const [toError, setToError] = React.useState<string | undefined>(undefined);
  const [check, setCheck] = React.useState<Check>(IDLE);
  /** The other inputs the person chose to move in the same run (the ones the build refuses are added whatever this holds). */
  const [chosen, setChosen] = React.useState<readonly string[]>([]);
  /** The person typed in the field: a check that answers later does not write over it. */
  const typed = React.useRef(false);
  /** The opening a check belongs to: the answer to a check of an earlier opening is dropped. */
  const round = React.useRef(0);
  const operation = remove ? 'remove_input' : 'move_pin';
  const form = useRunForm(props, operation, () => {
    setTo('');
    setToError(undefined);
    setCheck(IDLE);
    setChosen([]);
    typed.current = false;
    round.current++;
  });
  const name = projectName(info, id);
  const held = Array.isArray(info.inputs) ? info.inputs.find(i => i.id === input) ?? null : null;
  const frozen = held?.pin === 'static';

  async function checkUpdates(): Promise<void> {
    if (check.busy) return;
    const mine = round.current;
    setCheck({ busy: true, update: null, others: [], error: null });
    try {
      const got = await request<ProjectUpdates>('project_updates', { id });
      if (round.current !== mine) return;
      if (got?.digest !== info.digest) { setCheck({ busy: false, update: null, others: [], error: CHANGED }); return; }
      const rows = Array.isArray(got.inputs) ? got.inputs : [];
      const update = rows.find(u => u.id === input) ?? null;
      setCheck({ busy: false, update, others: rows.filter(u => u.id !== input && canMove(u)), error: update ? null : `The check says nothing of ${input}.` });
      // A release fills the field; a latest commit leaves it empty, which is that commit (the check reports only its first characters).
      if (update?.status === 'behind' && update.upstream && update.pin !== 'head' && !typed.current) { setTo(update.upstream); setToError(undefined); }
      // A frozen input moves only to a commit that is named: the check names the latest one of its upstream, whole, for the person to accept or replace.
      if (update?.status === 'frozen' && update.upstream_commit && !typed.current) { setTo(update.upstream_commit); setToError(undefined); }
    } catch (e) {
      if (round.current === mine) setCheck({ busy: false, update: null, others: [], error: message(e) });
    }
  }
  // The check goes as the dialog opens: what the upstreams say decides what this run moves.
  React.useEffect(() => {
    if (props.open && !remove) void checkUpdates();
  }, [props.open, remove, input]);
  const required = check.others.filter(mustMove).map(u => u.id);
  const also = [...required, ...chosen.filter(id => !required.includes(id) && check.others.some(u => u.id === id))];
  function submit(): void {
    if (remove) { void form.run({ input }); return; }
    const target = moveTarget(input, to, frozen);
    setToError(target.error ?? undefined);
    void form.run(target.error ? null : { input, to: target.to, also });
  }

  if (remove) return (
    <Dialog
      drawer
      open={props.open}
      onOpenChange={form.onOpenChange}
      title={`Remove ${input}`}
      description={`What only ${input} brought leaves ${name}. The AI harmonizes what remains.`}
      footer={<RunFooter form={form} submit={operationWords('remove_input').submit} destructive cancelFirst />}
    >
      <RunFormBody form={form} onSubmit={submit}>
        <RunFields form={form} />
      </RunFormBody>
    </Dialog>
  );

  const pin = held ? pinnedOf(held) : null, words = operationWords('move_pin'), update = check.update;
  return (
    <Dialog
      drawer
      open={props.open}
      onOpenChange={form.onOpenChange}
      title={`Move the pin of ${input}`}
      description={words.about}
      footer={<RunFooter form={form} submit={words.submit} />}
    >
      <RunFormBody form={form} onSubmit={submit}>
        {held ? (
          <DescriptionList items={[{ name: 'Pinned to', value: pin ? `${pin.title} · ${pin.line}` : '' }, { name: 'Source', value: held.url || 'Local source', code: true }]} />
        ) : null}
        <Column>
          <Cluster>
            <Button variant="outline" size="sm" loading={check.busy} loadingText="Checking…" onClick={() => void checkUpdates()}><Icon name="refresh" />Check for updates</Button>
            <Cluster role="status">
              {update ? <Badge variant="secondary">{updateLine(update)}</Badge> : null}
              {update?.note && update.status !== 'unknown' && update.status !== 'error' ? <Text variant="note">{update.note}</Text> : null}
            </Cluster>
          </Cluster>
          {check.error ? <RefusalLine>{check.error}</RefusalLine> : null}
        </Column>
        {check.others.length ? (
          <Column gap="sm">
            <Text variant="strong">Move in the same run</Text>
            {check.others.map(u => {
              const forced = mustMove(u);
              return (
                <Checkbox
                  key={u.id}
                  checked={forced || chosen.includes(u.id)}
                  disabled={forced}
                  onCheckedChange={on => setChosen(now => (on === true ? [...now, u.id] : now.filter(id => id !== u.id)))}
                  label={`${u.id}: ${updateLine(u)}${forced ? '. The build refuses its old pin, so it moves with this run' : ''}`}
                />
              );
            })}
          </Column>
        ) : null}
        <FormField label="Move to" help={frozen ? MOVE_FROZEN_HELP : MOVE_TO_HELP} error={toError}>
          <Input
            autoFocus
            data-autofocus=""
            value={to}
            placeholder={frozen ? undefined : 'v2.0.0'}
            autoComplete="off"
            spellCheck={false}
            mono
            onChange={e => { typed.current = true; setTo(e.currentTarget.value); setToError(undefined); }}
          />
        </FormField>
        <RunFields form={form} />
      </RunFormBody>
    </Dialog>
  );
}
