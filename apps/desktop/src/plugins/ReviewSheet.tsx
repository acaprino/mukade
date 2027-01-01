import * as React from 'react';
import { focusContent } from '@acaprino/sigrid/shell';
import { Badge, Button, Checkbox, Cluster, Column, Heading, Icon, Text } from '@acaprino/sigrid/primitives';
import { Dialog } from '@acaprino/sigrid/components';
import type { Operation, PiFilters, Review } from './types.ts';
import { noPiResources, removalLabel, removals, replacementCount } from './model.ts';
import { plainPath, plural } from './format.ts';
import { useRegistry } from './registry.tsx';
import { RefusalLine } from './errors.tsx';
import { useSync } from './useSync.tsx';
import { reasonOf, WARNINGS_TITLE, type Choice } from './words.ts';

const KINDS: Record<string, string> = { install: 'Install', update: 'Update', reinstall: 'Reinstall', activate: 'Activate', remove: 'Remove' };
const kindOf = (o: Operation): string => o.pi_review ? 'Restore' : o.replaces_existing ? 'Replace' : KINDS[o.kind] ?? o.kind;
/** The versions an operation moves between, whether the entry it removes has its files, and why the service planned it. */
const detailOf = (o: Operation): string => {
  const versions = o.kind === 'remove' ? o.from_version : (o.kind === 'update' || (o.replaces_existing && !o.pi_review))
    ? ((o.from_version || o.to_version) ? `${o.from_version || 'Version unknown'} → ${o.to_version}` : '') : o.to_version;
  return [versions, o.present === false ? 'files missing' : '', reasonOf(o)].filter(Boolean).join(' · ');
};
/** What the removals of a plan do, beside its buttons. */
const removalNote = ({ uninstall, missing }: { uninstall: number; missing: number }): string =>
  uninstall && missing ? `${plural(uninstall, 'plugin')} will be uninstalled and ${plural(missing, 'record')} without files cleared.`
    : missing ? `${plural(missing, 'record')} without files will be cleared.`
      : `${plural(uninstall, 'plugin')} will be uninstalled.`;

export function ReviewSheet() {
  const { snapshot } = useRegistry();
  const sync = useSync();
  const uid = React.useId();
  // The last sheet shown: the dialog stays mounted, closed, after it, so focus goes back to where it was opened from.
  const last = React.useRef<Review | null>(null);
  const confirmed = React.useRef<Review | null>(null);
  const [picked, setPicked] = React.useState<{ review: Review; choices: Map<Operation, PiFilters> } | null>(null);
  if (sync.review) last.current = sync.review;
  const review = sync.review ?? last.current;
  if (!review) return null;
  const piChoices = picked?.review === review ? picked.choices : new Map<Operation, PiFilters>();
  const selectResource = (op: Operation, key: keyof PiFilters, on: boolean) => {
    const filters = { ...(piChoices.get(op) ?? noPiResources) };
    if (on) delete filters[key];
    else filters[key] = [];
    setPicked({ review, choices: new Map(piChoices).set(op, filters) });
  };

  const plan = review.plan, ops = plan.operations, gone = removals(plan);
  const replacements = replacementCount(plan);
  const needsConfirmation = gone.total + replacements;
  const targets = snapshot?.registry.targets ?? [];
  const profile = (id: string) => plan.profiles?.[id] ?? targets.find(t => t.id === id);
  const scope = review.target_id ? profile(review.target_id)?.name ?? 'this harness' : null;
  const plugin = review.plugin_id ? snapshot?.registry.plugins.find(p => p.id === review.plugin_id)?.name ?? review.plugin_id : null;
  // The operations harness by harness, in the order the plan holds them.
  const groups: { id: string; name: string; ops: Operation[] }[] = [];
  for (const o of ops) {
    let group = groups.find(g => g.id === o.target_id);
    if (!group) {
      group = { id: o.target_id, name: profile(o.target_id)?.name ?? o.target_id, ops: [] };
      groups.push(group);
    }
    group.ops.push(o);
  }

  const apply = (choice: Choice): void => {
    confirmed.current = review;
    void sync.apply({ choice, piChoices });
  };
  let confirmLabel = removalLabel(plan);
  const restorations = ops.filter(o => o.pi_review).length;
  if (replacements > restorations) {
    const copies = plural(replacements - restorations, 'installed copy', 'installed copies');
    if (gone.total) confirmLabel = `${confirmLabel} and replace ${copies}`;
    else confirmLabel = `${replacements === ops.length ? 'Replace' : 'Apply and replace'} ${copies}`;
  }
  if (restorations) {
    const count = plural(restorations, 'Pi registration');
    confirmLabel = restorations === ops.length ? `Restore ${count}` : `${confirmLabel} and restore ${count}`;
  }
  if (plugin && ops.length === 1) confirmLabel = `${kindOf(ops[0]!)} ${plugin}`;
  const footer = (
    // Three buttons whose words count what they do: they wrap where the panel has no room for them on one line.
    <Cluster justify="end">
      <Button variant="outline" onClick={() => sync.closeReview()}>{ops.length ? 'Cancel' : 'Close'}</Button>
      {needsConfirmation > 0 && ops.length > needsConfirmation ? (
        <Button variant="outline" disabled={sync.busy} onClick={() => apply('skip')}>
          {replacements ? 'Apply other changes' : 'Apply without uninstalling'}
        </Button>
      ) : null}
      {ops.length ? (
        <Button
          variant={gone.uninstall > 0 ? 'destructive' : 'default'}
          autoFocus={needsConfirmation === 0}
          data-autofocus={needsConfirmation === 0 ? '' : undefined}
          disabled={sync.busy}
          onClick={() => apply('confirm')}
        >
          {confirmLabel}
        </Button>
      ) : null}
    </Cluster>
  );

  return (
    <Dialog
      drawer
      open={sync.review !== null}
      onOpenChange={open => { if (!open) sync.closeReview(); }}
      onCloseAutoFocus={event => {
        if (confirmed.current === review) {
          confirmed.current = null;
          event.preventDefault();
          focusContent();
        }
      }}
      title={plugin ? (scope ? `Review ${plugin} on ${scope}` : `Reinstall ${plugin}`) : scope ? `Sync ${scope}` : 'Review changes'}
      description={plugin ? 'Review the changes for this plugin before applying.' : `${scope ? 'Only the changes of this harness. ' : ''}Nothing changes until you apply.`}
      footer={footer}
    >
      <Column gap="lg" data-review-sheet="">
        {review.refusal ? <RefusalLine>{review.refusal}</RefusalLine> : null}
        {groups.map((g, i) => (
          <Column key={g.id} as="section" aria-labelledby={`${uid}-group-${i}`}>
            <Heading size="small" id={`${uid}-group-${i}`}>{g.name}</Heading>
            <Text variant="note" mono pre>{plainPath(profile(g.id)?.root ?? '')}</Text>
            <Column as="ul" gap="md">
              {g.ops.map((o, k) => (
                <Cluster key={`${o.plugin_id}-${o.kind}-${k}`} as="li" data-operation={o.kind} gap="md" align="start" wrap={false}>
                  <Badge tone={o.kind === 'remove' ? 'danger' : o.replaces_existing ? 'warning' : 'info'}>{kindOf(o)}</Badge>
                  <Column gap="xs">
                    <Text variant="strong" truncate>{o.name}</Text>
                    <Text variant="note" pre>{detailOf(o)}</Text>
                    {o.pi_source ? (
                      <Column gap="xs">
                        <Text mono pre>{o.pi_source.source}</Text>
                        <Text variant="note" mono pre>Pin · {o.pi_source.pin}</Text>
                        <Text variant="note" mono pre>SHA-256 · {o.pi_source.digest}</Text>
                      </Column>
                    ) : null}
                    {o.pi_review?.filters ? (
                      <Column gap="xs">
                        <Text>Restore the last observed Pi filters. An empty list disables that resource.</Text>
                        <Text mono pre>{JSON.stringify(o.pi_review.filters, null, 2)}</Text>
                      </Column>
                    ) : o.pi_review ? (
                      <Column gap="xs" role="group" aria-label={`Resources for ${o.name} on ${g.name}`}>
                        <Text>Previous filters are unknown. Choose what Pi may load. Extensions run code.</Text>
                        {(['extensions', 'skills', 'prompts', 'themes'] as const).map(key => (
                          <Checkbox key={key} id={`${uid}-pi-${i}-${k}-${key}`} label={`Allow ${key}`}
                            checked={(piChoices.get(o) ?? noPiResources)[key] === undefined}
                            onCheckedChange={on => selectResource(o, key, on === true)} />
                        ))}
                      </Column>
                    ) : null}
                  </Column>
                </Cluster>
              ))}
            </Column>
          </Column>
        ))}
        {ops.length ? null : <Text as="p" variant="muted">No change is ready to apply.</Text>}
        {plan.blockers.length > 0 ? (
          <Column as="section" aria-labelledby={`${uid}-blockers`}>
            <Heading size="small" id={`${uid}-blockers`} icon={<Icon name="alert" />}>Not ready yet</Heading>
            <Column as="ul" gap="md">
              {plan.blockers.map((b, k) => (
                <Column key={k} as="li" gap="xs">
                  <Text variant="strong" pre>{b}</Text>
                  <Text variant="note">It is left out of this sync.</Text>
                </Column>
              ))}
            </Column>
          </Column>
        ) : null}
        {(plan.warnings?.length ?? 0) > 0 ? (
          <Column as="section" aria-labelledby={`${uid}-warnings`}>
            <Heading size="small" id={`${uid}-warnings`} icon={<Icon name="alert" />}>{WARNINGS_TITLE}</Heading>
            <Column as="ul" gap="sm">
              {(plan.warnings ?? []).map((warning, k) => (
                <Column key={k} as="li" gap="xs">
                  <Text pre>{warning}</Text>
                </Column>
              ))}
            </Column>
          </Column>
        ) : null}
        {gone.total > 0 ? <Text variant="note" as="p">{removalNote(gone)}</Text> : null}
      </Column>
    </Dialog>
  );
}
