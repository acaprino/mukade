import type { ApplyProgress, Operation, Plan, Snapshot } from './types.ts';
import { appliedNotice, applyPayload, currentPlan, syncHeadline, uninstalls } from './model.ts';
import type { PiChoices, SyncHeadline } from './model.ts';
import { plural } from './format.ts';

/** Confirm the reviewed removals and replacements, or skip them and apply the rest. */
export type Choice = 'confirm' | 'skip';

/** The operations that run for the person's choice. */
export const executedOf = (plan: Plan, choice: Choice): Operation[] =>
  plan.operations.filter(o => choice === 'confirm' || (!uninstalls(o) && !o.replaces_existing));

/** What an apply of a plan sends and what it will run. */
export interface ApplyRequest {
  /** The body of `apply` (model.ts `applyPayload`): the plan, `allow_blocked` with blockers, `confirm_removals` equal to their number or `skip_removals`. */
  payload: Record<string, unknown>;
  /** What the note says while it runs. */
  progress: ApplyProgress;
}
/** The request for a plan, or null when it would run nothing (no operation is ready, or only removals and they are left out): such a plan is never sent. */
export function applyRequest(plan: Plan, choice: Choice, choices?: PiChoices): ApplyRequest | null {
  const executed = executedOf(plan, choice);
  if (!executed.length) return null;
  return {
    payload: applyPayload(plan, choice, choices),
    progress: { total: executed.length, names: [...new Set(executed.map(o => o.name))].join(', ') },
  };
}

/** Count verified changes and show the recovery step. Activity holds the command output. */
export function appliedMessage(
  plan: Plan,
  answer: Pick<Snapshot, 'applied' | 'skipped_removals' | 'skipped_replacements' | 'left_out' | 'failures' | 'failure_summary'>,
): string {
  const skipped = answer.skipped_removals ?? 0,
    replacements = answer.skipped_replacements ?? 0;
  const left = answer.left_out?.length ?? 0;
  const applied = answer.applied ?? plan.operations.length - skipped - replacements;
  return [
    appliedNotice(applied, skipped),
    replacements ? `${plural(replacements, plan.operations.some(o => o.pi_review) ? 'change' : 'replacement')} left for review.` : '',
    left ? `${left} left out.` : '',
    answer.failure_summary ?? (answer.failures?.length ? answer.failures.join(' ') : ''),
  ]
    .filter(Boolean)
    .join(' ');
}

export function reasonOf(o: Operation): string {
  switch (o.reason) {
    case 'Missing desired distribution':
      return 'Not installed yet';
    case 'Not in desired registry for this target':
      return 'Not in your list for this harness';
    case 'Reconcile desired artifact':
      return o.kind === 'activate'
        ? 'Installed but switched off'
        : o.kind === 'reinstall'
          ? 'Installed again on request'
          : o.from_version && o.from_version !== o.to_version
            ? 'New version'
            : 'The build changed';
    default:
      return o.reason;
  }
}

/** What each operation kind is called in the list of what a check found. */
const CHANGE_WORDS: [string, string][] = [
  ['install', 'install'],
  ['update', 'update'],
  ['replace', 'replacement'],
  ['restore', 'restoration'],
  ['reinstall', 'reinstall'],
  ['activate', 'activation'],
  ['remove', 'removal'],
];
/** One or two names as they are; more, the first and how many are left. */
export const nameList = (names: string[]): string => (names.length > 2 ? `${names[0]} and ${names.length - 1} more` : names.join(' and '));

export type NoteKind = 'applying' | 'checking' | SyncHeadline['kind'];
export type NoteTone = 'ok' | 'info' | 'warn';
export interface Note {
  kind: NoteKind;
  tone: NoteTone | null;
  title: string;
  text: string;
  lead: boolean;
}
const note = (kind: NoteKind, tone: NoteTone | null, title: string, text: string, lead = false): Note => ({
  kind,
  tone,
  title,
  text,
  lead,
});

export function noteOf(snapshot: Snapshot, plan: Plan | null, doing: { checking: boolean; progress: ApplyProgress | null }): Note {
  if (doing.progress) return note('applying', 'info', `Applying ${plural(doing.progress.total, 'change')}…`, doing.progress.names);
  if (doing.checking)
    return note('checking', null, 'Checking sources and harnesses…', 'Reading what is installed and looking for new versions.');
  const h = syncHeadline(snapshot, plan);
  const harnesses = h.unreadable.filter(u => !u.count).map(u => u.target.name);
  const unreadable = !h.unreadable.length ? '' : harnesses.length ? `${nameList(harnesses)} cannot be read` : 'A plugin cannot be read';
  switch (h.kind) {
    case 'no-harness':
      return note(h.kind, 'warn', 'No harness is managed', 'Mukade needs at least one harness to install plugins into.');
    case 'not-checked':
      return note(
        h.kind,
        null,
        'Not checked yet',
        'Check now to compare your list with what is installed and to look for new versions.',
        true,
      );
    case 'changed':
      return note(
        h.kind,
        null,
        'Your list changed since the last check',
        'Check now to see what the change means for your harnesses.',
        true,
      );
    case 'installed':
      return note(
        h.kind,
        null,
        'A plugin was installed since the last check',
        'Check now to see whether the rest of your list is in sync.',
        true,
      );
    case 'changes': {
      const parts = CHANGE_WORDS.filter(([kind]) => h.byKind[kind]).map(([kind, word]) => plural(h.byKind[kind]!, word));
      const bits = [
        parts.join(', '),
        h.blockers ? `${plural(h.blockers, 'item')} not ready yet` : '',
        unreadable,
        h.errors ? `${plural(h.errors, 'source')} could not be checked` : '',
      ].filter(Boolean);
      const title = h.byKind.restore === h.operations
        ? `${plural(h.operations, 'restoration')} to review`
        : h.byKind.replace === h.operations
          ? `${plural(h.operations, 'replacement')} to review`
          : `${plural(h.operations, 'change')} ready to apply`;
      const action = h.byKind.restore
        ? 'Review Pi resource filters before restoring missing registrations.'
        : h.byKind.replace
        ? 'Review the installed and proposed versions before replacing a copy.'
        : snapshot.registry.settings.auto_sync
          ? 'Automatic sync is on.'
          : 'Apply when ready.';
      return note(h.kind, 'info', title, `${bits.length ? `${bits.join(' · ')}. ` : ''}${action}`);
    }
    case 'unreadable':
      return note(h.kind, 'warn', unreadable, 'Check the harness settings and try again.', true);
    case 'sources': {
      const one = h.errors === 1;
      return note(
        h.kind,
        'warn',
        `${plural(h.errors, 'source')} could not be checked`,
        `Mukade could not resolve ${one ? 'it' : 'them'}, so it cannot say ${one ? 'it is' : 'they are'} up to date.${h.blockers ? ` ${plural(h.blockers, 'item')} not ready yet.` : ''} Check again when ${one ? 'it answers' : 'they answer'}.`,
        true,
      );
    }
    case 'blocked': {
      const b = currentPlan(snapshot, plan)?.blockers ?? [];
      return note(
        h.kind,
        'warn',
        'Some plugins are not ready',
        b.length
          ? `${b[0]}${b.length > 1 ? ` and ${b.length - 1} more` : ''}. Mukade leaves them out until they are fixed.`
          : `${plural(h.blockers, 'item')} ${h.blockers === 1 ? 'is' : 'are'} not ready yet. Mukade leaves them out until they are fixed.`,
        true,
      );
    }
    case 'ok':
      return note(h.kind, 'ok', 'Everything is in sync', 'What is installed on your harnesses matches your list.');
  }
}

export const noteShown = (n: Note): boolean => n.kind !== 'ok';

export const WARNINGS_TITLE = 'A host may pick the wrong skill';

/** The kinds of the headline that say something is wrong (a harness, a source or a plugin that cannot be read or is not ready): the others are a step still to take. */
const WRONG: readonly SyncHeadline['kind'][] = ['blocked', 'unreadable', 'sources'];

export interface Chip {
  text: string;
  tone: 'ok' | 'info' | 'warn';
}
export function chipOf(h: SyncHeadline): Chip {
  const text = {
    'no-harness': 'No harness',
    'not-checked': 'Not checked yet',
    changed: 'List changed',
    installed: 'Check the rest',
    changes: `${plural(h.operations, 'change')} waiting`,
    blocked: 'Needs attention',
    unreadable: h.unreadable.length && h.unreadable.every(u => u.count) ? 'A plugin cannot be read' : 'A harness cannot be read',
    sources: 'Sources not checked',
    ok: 'In sync',
  }[h.kind];
  const tone = h.kind === 'ok' ? 'ok' : WRONG.includes(h.kind) ? 'warn' : 'info';
  return { text, tone };
}
