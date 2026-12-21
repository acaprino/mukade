import { ConfirmDialog } from '@acaprino/sigrid/components';
import { useNotify } from '@acaprino/sigrid/shell';
import { harnessNames, text } from '../../../model.ts';
import type { FactoryVersions } from '../../../types.ts';
import { message } from '../../../format.ts';
import { exporterUpgrade, rebuildPayload } from './jobs.ts';
import { useJobs } from './useJobs.tsx';

export interface RebuildTarget extends FactoryVersions {
  project?: { name?: string };
  plugin?: { name?: string };
  digest: string;
  export_harnesses?: readonly string[];
}

export interface RebuildDialogProps {
  id: string;
  info: RebuildTarget;
  open: boolean;
  onOpenChange(open: boolean): void;
}

/** Rebuild: the installed Mukade builds the same package again (`rebuild_project`), with no AI run and no cost, so the file gets the builds of every harness this Mukade knows (an older
 * Mukade made it without the ones it learned since). The version moves by a patch, which a harness needs to take the new build: that is not taken back from here, so it is asked first.
 * The run's card says how it went; a refusal (another run goes, the file changed) is a notice, and nothing started. */
export function RebuildDialog({ id, info, open, onOpenChange }: RebuildDialogProps) {
  const jobs = useJobs();
  const notify = useNotify();
  const name = text(info.project?.name) || text(info.plugin?.name) || id;
  const upgrade = exporterUpgrade(info);
  const missing = upgrade.missing.map(h => harnessNames[h] ?? h);
  async function rebuild(): Promise<void> {
    onOpenChange(false);
    try {
      await jobs.start('rebuild_project', rebuildPayload(id, info.digest));
    } catch (e) {
      notify(message(e), { kind: 'error' });
    }
  }
  const versionDetail = upgrade.current
    ? ` with Mukade ${upgrade.current}${upgrade.builtWith && upgrade.builtWith !== upgrade.current ? ` (currently Mukade ${upgrade.builtWith})` : ''}`
    : ' with this version of Mukade';
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={onOpenChange}
      title={`Rebuild ${name}?`}
      description={`Re-exports the same harmonized package${versionDetail}: no AI run, no cost.${missing.length ? ` Adds builds for ${missing.join(', ')}.` : ''} The version goes up by a patch, so your harnesses take the new build.`}
      confirmLabel="Rebuild (no AI)"
      destructive={false}
      onConfirm={() => void rebuild()}
    />
  );
}
