import * as React from 'react';
import { Badge, Button, Card, Cell, Cluster, Column, Count, Icon, Input, Section, Text, Textarea } from '@acaprino/sigrid/primitives';
import { Empty, FormField, ItemList, ItemRow } from '@acaprino/sigrid/components';
import { engineOf } from '../../model.ts';
import { useRegistry } from '../../registry.tsx';
import { useProject } from '../../state/useProject.tsx';
import { useNotify } from '@acaprino/sigrid/shell';
import { noteTold, tellNote } from '../../state/project.ts';
import { message, plural } from '../../format.ts';
import { outputsOf, readAnswer } from './graph-model.ts';
import type { Outcome } from './graph-model.ts';
import { GroupHeading, Sentences, StepList } from './Details.tsx';
import type { ProjectData } from './data.ts';
import { asking, noteText, simulateLabel, whoLine } from './lines.ts';

/** The examples panel and the always-visible prompt simulator bar: a request to simulate, and the project's documented examples. What lights the graph is one of three things, and the page decides none of them:
 * a documented example (its own decision, resolved by the factory: no call), the AI's decision for a free-text request (`simulate {id, task, run}`, validated by the
 * factory with the runtime's rules, stopped with `cancel_simulation {run}`), or the reason there is none. Nothing is matched by words. */

// The engine in the words of the interface (what a free-text request uses and may cost, who answered it) is lines.ts, pure, so its branches are tested under Node.
/** A name for a run, as the runtime lets one be named (letters, digits, `-` and `_`, 64 at most): unique, so a run left over from an earlier page is never taken for this one. */
const newRun = (): string => globalThis.crypto?.randomUUID?.() ?? `run-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;

/** Shared simulation logic used by both the always-visible bar above the decision graph and the Examples panel. */
export function usePromptSimulation(focusBox: () => void, focusGo: () => void) {
  const { request, snapshot } = useRegistry();
  const project = useProject();
  const notify = useNotify();
  const view = project.view;
  const sim = view?.sim ?? null;
  const engine = engineOf(snapshot?.registry.settings);
  const running = sim?.run !== null;

  const stopWaiting = React.useCallback((): boolean => {
    const run = project.current()?.sim.run ?? null;
    if (run === null) return false;
    project.patchSim(s => s.run === run ? { run: null } : null);
    request('cancel_simulation', { run }).catch(() => { /* nothing is waiting for it */ });
    return true;
  }, [project, request]);

  const simulate = React.useCallback(async (): Promise<void> => {
    const now = project.current();
    if (!now || now.sim.run !== null) return;
    const task = now.sim.task.trim();
    if (!task) { project.patchSim({ error: 'Write a request first.' }); focusBox(); return; }
    const mine = newRun();
    project.patchSim({ run: mine, error: '', example: null, result: null });
    project.select(s => s?.kind === 'example' ? null : s);
    tellNote();
    let outcome: Outcome;
    try { outcome = readAnswer(await request<unknown>('simulate', { id: now.id, task, run: mine }), task); }
    catch (e) { outcome = { kind: 'failed', asked: task, message: message(e) }; }
    project.patchSim(s => s.run === mine ? { run: null, result: outcome } : null);
  }, [project, request, focusBox]);

  const cancel = React.useCallback((): void => {
    if (!stopWaiting()) return;
    focusGo();
    notify('Stopped waiting for the answer.');
  }, [stopWaiting, focusGo, notify]);

  const clear = React.useCallback((): void => {
    project.patchSim({ example: null, result: null });
    focusBox();
  }, [project, focusBox]);

  return { project, view, sim, engine, running, stopWaiting, simulate, cancel, clear };
}

/** The request bar right above the decision graph: the simulation of the Examples panel in one line, with the panel's own names (Try a request, Simulate), so the two read as
 * one thing; it is not drawn while the panel is open or the window is narrow (Workspace.tsx). Its label is in sight, not only a placeholder. */
export function PromptSimulatorBar({ data }: { data: ProjectData }) {
  const ids = React.useId(), boxId = `${ids}-prompt`, goId = `${ids}-run`, labelId = `${ids}-label`;
  const known = React.useMemo(() => new Set(data.caps.map(c => c.id)), [data]);
  const focusBox = React.useCallback(() => document.getElementById(boxId)?.focus(), [boxId]);
  const focusGo = React.useCallback(() => document.getElementById(goId)?.focus(), [goId]);
  const { project, view, sim, engine, running, simulate, cancel, clear } = usePromptSimulation(focusBox, focusGo);
  if (!view || !sim || !data.caps.length) return null;

  const outcome = sim.example === null ? sim.result : null;
  const hasLit = sim.example !== null || (outcome?.kind === 'decision' && outcome.steps.length > 0);
  return (
    <Column pad="sm">
      <Column gap="xs">
        <Cluster gap="sm">
          <Text variant="strong" id={labelId}>Try a request</Text>
          <Cell grow>
            <Input
              id={boxId}
              aria-labelledby={labelId}
              placeholder="As you would write it to your coding agent"
              value={sim.task}
              onChange={e => project.patchSim({ task: e.currentTarget.value, error: '' })}
              onKeyDown={e => { if (e.key === 'Enter' && !running) { e.preventDefault(); void simulate(); } }}
            />
          </Cell>
          <Button id={goId} variant="outline" size="sm" loading={running} loadingText={`Asking ${asking(engine)}…`} onClick={() => void simulate()}>
            <Icon name="play" />{simulateLabel(engine)}
          </Button>
          {running ? <Button variant="ghost" size="sm" aria-label="Cancel the simulation" onClick={cancel}>Cancel</Button> : null}
          {!running && (hasLit || outcome) ? <Button variant="ghost" size="sm" aria-label="Clear the simulation" onClick={clear}>Clear</Button> : null}
        </Cluster>
        {sim.error ? <Text variant="note" tone="danger" role="alert">{sim.error}</Text> : null}
        {outcome?.kind === 'decision' ? (
          <Cluster gap="xs">
            <Badge tone={outcome.status === 'selected' ? 'success' : 'warning'}>
              {outcome.status === 'selected' ? plural(outcome.steps.length, 'step') : outcome.status === 'no_match' ? 'No match' : 'Needs clarification'}
            </Badge>
            {outcome.steps.map((s, idx) => (
              known.has(s.capability)
                ? <Button key={`${s.capability}-${idx}`} variant="ghost" size="xs" onClick={() => project.select({ kind: 'capability', id: s.capability })}>{idx + 1}. {s.capability}</Button>
                : <Text key={`${s.capability}-${idx}`} variant="note">{idx + 1}. {s.capability}</Text>
            ))}
            {outcome.reason ? <Text variant="note" truncate title={outcome.reason}>{outcome.reason}</Text> : null}
          </Cluster>
        ) : outcome?.kind === 'failed' ? (
          <Text variant="note" tone="danger" role="alert">{outcome.message}</Text>
        ) : outcome?.kind === 'invalid' ? (
          <Text variant="note" tone="danger" role="status">Invalid AI answer: {outcome.errors[0] ?? 'check Settings → AI.'}</Text>
        ) : null}
      </Column>
    </Column>
  );
}

export interface ExamplesPanelProps {
  data: ProjectData;
  /** Called when an example was chosen: a drawer that holds the panel closes, so the graph and the details are in sight. */
  onChosen(): void;
}

export function ExamplesPanel({ data, onChosen }: ExamplesPanelProps) {
  const ids = React.useId(), boxId = `${ids}-request`, goId = `${ids}-simulate`, noteId = `${ids}-note`;
  const known = React.useMemo(() => new Set(data.caps.map(c => c.id)), [data]);
  const focusBox = React.useCallback(() => document.getElementById(boxId)?.focus(), [boxId]);
  const focusGo = React.useCallback(() => document.getElementById(goId)?.focus(), [goId]);
  const { project, view, sim, engine, running, stopWaiting, simulate, cancel, clear } = usePromptSimulation(focusBox, focusGo);
  if (!view || !sim) return null;
  const explain = !noteTold();
  const toCapability = (id: string) => project.select({ kind: 'capability', id });

  /** A documented example lights its branch; the same one again, while it is shown, puts it out. Looking at an example is the end of waiting for the AI. */
  function choose(i: number): void {
    const now = project.current();
    if (!now) return;
    stopWaiting();
    const on = now.sim.example === i && now.selected?.kind === 'example' && now.selected.id === String(i);
    project.patchSim({ example: on ? null : i, result: null });
    project.select(on ? null : { kind: 'example', id: String(i) });
    if (!on) onChosen();
  }

  if (!data.caps.length) return <Empty title="No decision graph" description="This project’s plugin has no capabilities to choose between, so there is nothing to simulate." />;
  return (
    <Column gap="xl">
      <Section level={3} title="Try a request" icon={<Icon name="ai" />}>
        <FormField id={boxId} label="Request to simulate" help="Write it as you would to your coding agent: the graph shows which branch it activates, and in what order." error={sim.error || undefined}>
          <Textarea rows={3} value={sim.task} aria-describedby={explain ? noteId : undefined} onChange={e => project.patchSim({ task: e.currentTarget.value, error: '' })} />
        </FormField>
        <Cluster>
          <Button id={goId} variant="outline" loading={running} loadingText={`Asking ${asking(engine)}…`} onClick={() => void simulate()}><Icon name="play" />{simulateLabel(engine)}</Button>
          {running ? <Button variant="ghost" onClick={cancel}>Cancel</Button> : null}
        </Cluster>
        {explain ? <Text as="p" variant="note" id={noteId}>{noteText(engine)}</Text> : null}
        {sim.result && sim.example === null ? <Result outcome={sim.result} known={known} onCapability={toCapability} onClear={clear} /> : null}
      </Section>
      <Section level={3} title="Documented examples" icon={<Icon name="tasks" />} end={<Count value={data.examples.length} label={data.examples.length === 1 ? 'example' : 'examples'} />}>
        {data.examples.length ? (
          <ItemList aria-label="Documented examples">
            {data.examples.map((e, i) => {
              const intents = e.steps.map(s => s.intent).filter((x): x is string => !!x), outs = outputsOf(e, data.caps);
              const asked = [e.task, e.stack.length ? `With ${e.stack.join(', ')}` : ''].filter(Boolean).join(' · ');
              return (
                <ItemRow
                  key={i}
                  current={sim.example === i}
                  onClick={() => choose(i)}
                  title={e.title}
                  description={asked || undefined}
                  facts={[
                    ...(intents.length ? [{ text: <Text truncate title={`Intent ${intents.join(' → ')}`}>Intent <Text mono>{intents.join(' → ')}</Text></Text> }] : []),
                    ...(outs.length ? [{ text: <Text truncate title={`Output ${outs.join(', ')}`}>Output {outs.join(', ')}</Text> }] : []),
                  ]}
                />
              );
            })}
          </ItemList>
        ) : <Text as="p" variant="muted">This project documents no example yet.</Text>}
      </Section>
    </Column>
  );
}

/** The outcome of a free-text request: the AI's decision (its status, the request, the steps in order, the reason and the questions), an answer that was no valid decision, or a call that did not run. */
function Result({ outcome: o, known, onCapability, onClear }: { outcome: Outcome; known: Set<string>; onCapability(id: string): void; onClear(): void }) {
  const clear = <Cluster><Button variant="ghost" size="sm" onClick={onClear}>Clear</Button></Cluster>;
  const asked = <Text as="p" variant="soft" pre>“{o.asked}”</Text>;
  if (o.kind === 'failed') return (
    <Card pad="md" gap="sm" role="alert">
      <Cluster><Badge tone="danger">Could not run</Badge></Cluster>
      {asked}
      <Text as="p" variant="strong">The simulation could not run</Text>
      <Text as="p" variant="soft" pre>{o.message}</Text>
      <Text as="p" variant="note">When the message is about the model or its limit, the budget, the engine, its address or its key, check Settings → AI.</Text>
      {clear}
    </Card>
  );
  if (o.kind === 'invalid') return (
    <Card pad="md" gap="sm" role="status">
      <Cluster><Badge tone="danger">Invalid answer</Badge></Cluster>
      {asked}
      <Text as="p" variant="strong">The AI’s answer was not a valid decision</Text>
      {o.errors.length ? <Sentences items={o.errors} /> : <Text as="p" variant="note">No reason was given.</Text>}
      <Text as="p" variant="note">Nothing from it is shown on the graph.</Text>
      {o.who ? <Text as="p" variant="note">{whoLine(o.who)}</Text> : null}
      {clear}
    </Card>
  );
  const status = o.status === 'selected' ? plural(o.steps.length, 'step') : o.status === 'no_match' ? 'No match' : 'Needs clarification';
  return (
    <Card pad="md" gap="sm" role="status">
      <Cluster><Badge tone={o.status === 'selected' ? 'success' : 'warning'}>{status}</Badge>{o.stack.length ? <Text variant="note">With {o.stack.join(', ')}</Text> : null}</Cluster>
      {asked}
      {o.steps.length ? <><GroupHeading icon="listOrdered">Steps, in order</GroupHeading><StepList steps={o.steps} known={known} onCapability={onCapability} /></> : null}
      {o.reason ? <Text as="p" variant="soft" pre>{o.reason}</Text> : null}
      {o.questions.length ? <Sentences items={o.questions} /> : null}
      {o.who ? <Text as="p" variant="note">{whoLine(o.who)}</Text> : null}
      {clear}
    </Card>
  );
}
