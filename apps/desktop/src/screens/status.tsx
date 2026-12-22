// The line at the start of the foot: the job that runs, what the window last said, or what the stores hold when there is nothing to
// say. One live region: a screen reader hears the phrase when it changes.
import { Badge, Text } from '@acaprino/sigrid/primitives';
import type { State } from '../state.ts';

/** `phase`: what an AI run of a plugin project is doing, while no job of the window runs. */
export function StatusLine({ state, phase }: { state: State; phase?: string }) {
  const job = state.job ?? phase;
  const failed = !job && state.statusError;
  return (
    <>
      {job ? <Badge tone="info">Working</Badge> : failed ? <Badge tone="danger">Error</Badge> : null}
      <Text role="status" truncate>{job ?? (state.status === 'Ready' && state.counts ? state.counts : state.status)}</Text>
    </>
  );
}
