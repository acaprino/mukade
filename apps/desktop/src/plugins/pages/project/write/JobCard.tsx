import * as React from 'react';
import { Badge, Button, Card, Cell, Cluster, Column, Grid, Heading, Icon, Progress, Text, type BadgeTone } from '@acaprino/sigrid/primitives';
import { AgentTrail, DescriptionList } from '@acaprino/sigrid/components';
import type { ButtonProps } from '@acaprino/sigrid/primitives';
import type { Job } from '../../../types.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { message, money } from '../../../format.ts';
import { harnessNames } from '../../../model.ts';
import { useRegistry } from '../../../registry.tsx';
import { NOT_CANCELLABLE, activityLine, adaptationTitle, canCancel, isRunning, jobTitle, lastOver, outcomeOf, phaseWords, runLimit, runningOn, startedAt } from './jobs.ts';
import { useJobs } from './useJobs.tsx';

/** The AI run of a project (mockup board 3): while it goes, its title, phase, time, budget and log, and Cancel; once it is over, what came of it in the runtime's words, until
 * the person puts it away. At the top of the workspace it is the open project's run (`projectId`); above the list of projects, with `projectId` null, the run that makes a
 * new project. The runs are the runtime's (`useJobs`), so the card is there again when the project or the tab is left and opened again: it is read from `jobs`, never
 * kept by the page.
 *
 * Which outcome it shows: a run that did not succeed (failed, cancelled, interrupted) until it is dismissed or a later run is over; a run that succeeded only when this window
 * saw it going, so an old success read from the runtime's list is not said again at every opening. What was dismissed, and what was seen going, is kept for the window's
 * session (as `noFolderShell` in Workspace.tsx), not across a reload. */

/** The runs this window saw going, and the outcomes the person put away. */
const seen = new Set<string>();
const dismissed = new Set<string>();

/** What a run became, in a word beside its outcome. */
const ENDED: Record<string, string> = { completed: 'Done', failed: 'Failed', cancelled: 'Cancelled', interrupted: 'Interrupted' };
const TONES: Record<string, BadgeTone> = { completed: 'success', failed: 'danger', cancelled: 'warning', interrupted: 'warning' };

/** A time a run has been going, from seconds: "48 s", "6 min 12 s", "1 h 4 min". */
export function since(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  return m < 60 ? `${m} min ${s % 60} s` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

/** A button of a change of the project: off, with the reason as its hint (Sigrid's `disabledReason`: still reached and hovered), while `off` says why. */
export function GatedButton({ off, disabled, title, ...props }: ButtonProps & { off: string | null }) {
  const why = off ?? undefined;
  return <Button {...props} disabled={off !== null || disabled} disabledReason={why} title={why === undefined ? title : undefined} />;
}

/** The runs a card is about: the project's (`projectId`), or, with null, the ones that make a new project. */
const about = (projectId: string | null) => (job: Job): boolean => job.kind === 'project' && (projectId === null ? job.operation === 'create' : job.project_id === projectId);

export interface JobCardProps {
  /** The project whose run the card shows; null for the run that makes a new project (above the list). */
  projectId: string | null;
  /** The card is in a region without a padding of its own: it keeps its distance from the edges. */
  inset?: boolean | undefined;
}

/** The project's active run and its last outcome. The project list shows all active runs. */
export function JobCard({ projectId, inset = false }: JobCardProps) {
  const jobs = useJobs();
  const notify = useNotify();
  const [, put] = React.useState(0);
  const mine = about(projectId);
  const own = projectId === null ? jobs.jobs.find(j => isRunning(j) && mine(j)) ?? null : runningOn(jobs.jobs, projectId);
  const active = projectId === null ? jobs.active : [own ?? jobs.running].filter(job => job !== null);
  for (const job of active) seen.add(job.id);
  const last = own ? null : projectId === null ? [...jobs.jobs].filter(j => !isRunning(j) && mine(j)).sort((a, b) => startedAt(b) - startedAt(a))[0] ?? null : lastOver(jobs.jobs, projectId);
  const said = last && !dismissed.has(last.id) && !(last.status === 'completed' && !seen.has(last.id)) ? outcomeOf(last) : null;
  if (!active.length && !said) return null;
  const cancel = (job: Job): void => { jobs.cancel(job.id).catch(e => notify(message(e), { kind: 'error' })); };
  const dismiss = (): void => { if (last) { dismissed.add(last.id); put(n => n + 1); } };
  return (
    <Column gap="md" pad={inset ? 'md' : undefined}>
      {last && said ? (
        <Card as="section" aria-label={last.operation === 'rebuild' ? 'Rebuild' : 'AI run'} pad="md">
          <Cluster align="start" wrap={false}>
            <Cell grow>
              <Column gap="xs" role={said.error ? 'alert' : 'status'}>
                <Cluster><Badge variant="secondary" tone={TONES[last.status]}>{ENDED[last.status] ?? last.status}</Badge></Cluster>
                <Text as="p" pre>{said.text}</Text>
                {typeof last.cost_usd === 'number' ? <Text as="p" variant="note">{`The AI run spent ${money(last.cost_usd)}.`}</Text> : null}
                {last.status !== 'completed' && last.log_path ? <Text as="p" variant="note">Log: <Text mono>{last.log_path}</Text></Text> : null}
              </Column>
            </Cell>
            <Button variant="ghost" size="sm" onClick={dismiss}>Dismiss</Button>
          </Cluster>
        </Card>
      ) : null}
      {active.map(job => <RunningCard key={job.id} job={job} elsewhere={!mine(job)} cancelling={jobs.cancelling.includes(job.id)} onCancel={() => cancel(job)} />)}
    </Column>
  );
}

/** A run that goes: what it is, where it is, what its agent did last (`activity`, read from its log), for how long, on which model, at most what it costs, when the runtime stops it, where it writes its
 * log, and Cancel. The trail shows only the runtime phases this card has observed (`phaseWords`). Until a phase arrives, the bar shows indeterminate progress. A run asked to stop says so until the runtime ends it. In the phase where the project is built and saved the runtime
 * ignores a Cancel, so the card offers none and says why. `elsewhere` is a run that is not this page's own (another project's, an adaptation): the card says whose it is. */
export function RunningCard({ job, cancelling, onCancel, elsewhere = false }: { job: Job; cancelling: boolean; onCancel(): void; elsewhere?: boolean | undefined }) {
  const [now, setNow] = React.useState(() => Date.now());
  const [observed, setObserved] = React.useState(() => ({ id: job.id, phases: [job.phase] }));
  const phases = observed.id === job.id ? observed.phases : [job.phase];
  if (observed.id !== job.id || phases.at(-1) !== job.phase) {
    setObserved({ id: job.id, phases: observed.id === job.id ? [...phases, job.phase] : phases });
  }
  React.useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const { snapshot } = useRegistry();
  const began = startedAt(job), saving = !canCancel(job), ofProject = job.kind === 'project', noAi = job.operation === 'rebuild';
  // An adaptation is called by the names of its plugin and its harness, as in Activity, never by their ids.
  const title = ofProject ? jobTitle(job) : adaptationTitle(job, snapshot?.registry.plugins ?? []);
  // What the agent did last, from its log: the one sign that a long run is still at work.
  const doing = activityLine(job, now / 1000);
  const budget = typeof job.budget_usd === 'number' && Number.isFinite(job.budget_usd) ? `up to ${money(job.budget_usd)}` : '';
  // Whose run it is, for a run that is not this page's own. An adaptation says it in its title.
  const whose = !elsewhere || noAi || !ofProject || job.operation === 'create' ? '' : job.project_id ?? '';
  return (
    <Card as="section" aria-label={noAi ? 'Rebuild' : 'AI run'} pad="md">
      <Grid min="md" gap="xl">
        <Column>
          <Cluster>
            <Heading size="small" level={2} icon={<Icon name="ai" />}><Text truncate>{title}</Text></Heading>
            {cancelling && !saving ? <Badge tone="warning">Stopping</Badge> : null}
          </Cluster>
          <Text role="status" srOnly>{phaseWords(job.phase)}</Text>
          {job.phase ? (
            <AgentTrail variant="plain" steps={phases.filter(Boolean).map((phase, index, list) => ({
              id: `${index}-${phase}`,
              title: phaseWords(phase),
              state: index === list.length - 1 ? 'running' : 'done',
            }))} />
          ) : <Progress value={null} size="sm" aria-label={`${title}: in progress`} />}
          {job.message ? <Text as="p" variant="note">{job.message}</Text> : null}
        </Column>
        <Column>
          <DescriptionList
            items={[
              ofProject && { name: 'Agent', value: noAi ? 'None: no AI run, no cost' : (job.agent ? (harnessNames[job.agent] ?? job.agent) : 'Claude Code') },
              doing !== null && { name: 'Now', value: <Text pre truncate title={doing}>{doing}</Text> },
              whose !== '' && { name: 'Project', value: <Text pre>{whose}</Text> },
              !!job.model && { name: 'Model', value: job.model },
              budget !== '' && { name: 'Budget', value: budget },
              began ? { name: 'Time', value: since(now / 1000 - began) } : null,
              { name: 'Limit', value: `Each step stops after ${runLimit(job)} min` },
              job.log_path ? { name: 'Log', value: job.log_path, code: true } : null,
            ]}
          />
          {saving
            ? <Text as="p" variant="soft">{NOT_CANCELLABLE}</Text>
            : <Cell align="start"><Button variant="outline" loading={cancelling} loadingText="Stopping…" onClick={onCancel}><Icon name="stop" />Cancel</Button></Cell>}
        </Column>
      </Grid>
    </Card>
  );
}
