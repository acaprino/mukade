// The harness finder's part of the Harnesses page (state, no screen): every copy of a harness `vago list` finds on this computer, the
// one selected and what `vago describe` says of it, the upstream versions when asked, the filter of the page, and the registering
// of the portable copies a scan finds. screens/harnesses.tsx draws the copies and screens/installation.tsx the details.

import { api, errorText } from './api.ts';
import type { Controller } from './controller.ts';
import {
  feedErrorsOfCopies, groupCopies, hasUpdateAvailable, isListed, keepLatestVersions, scanNotice,
  type CopyGroup, type FinderStartup, type InstallationDescription, type InstallationRecord,
} from './finder.ts';
import { Store } from './store.ts';

export type LoadStatus = 'idle' | 'loading' | 'ready' | 'error';

export class FinderController extends Store {
  /** The `vago` beside the window, once it has answered `--identity`. */
  startup: FinderStartup | null = null;
  /** Why `vago --identity` failed, for About. */
  startupError: string | null = null;
  records: readonly InstallationRecord[] = [];
  status: LoadStatus = 'idle';
  error: string | null = null;
  warnings: readonly string[] = [];
  /** Why a harness's upstream feed could not be read, by harness id. */
  updateErrors: Readonly<Record<string, string>> = {};
  checkingUpdates = false;
  /** When the feeds were last asked. */
  checkedAt: Date | null = null;
  /** The filter of the page, over the harnesses and their copies. */
  query = '';
  selected: string | null = null;
  detailsOpen = false;
  description: InstallationDescription | null = null;
  describeStatus: LoadStatus = 'idle';
  describeError: string | null = null;
  // A later request wins: an answer that comes after it is dropped.
  private listRun = 0;
  private describeRun = 0;

  private readonly app: Pick<Controller, 'report' | 'setJob'>;

  constructor(app: Pick<Controller, 'report' | 'setJob'>) {
    super();
    this.app = app;
  }

  /** The page was opened: the copies are read once. */
  async show(): Promise<void> {
    if (this.status === 'idle') await this.refresh();
  }

  /** The copies of `harness`, in the order `vago list` gives them, and the home a program left behind. */
  copiesOf(harness: string): InstallationRecord[] {
    return this.records.filter((record) => record.harness === harness && isListed(record));
  }

  /** The copies of the harnesses that have no card of their own (`known`), one group per harness. */
  groupsOutside(known: ReadonlySet<string>): CopyGroup[] {
    return groupCopies(this.records, known);
  }

  setQuery(query: string): void {
    this.query = query;
    this.changed();
  }

  /** Which `vago` answers, for About: asked once. */
  async identify(): Promise<void> {
    if (this.startup) return;
    try {
      this.startup = await api.finderStartup();
      this.startupError = null;
    } catch (error) {
      this.startupError = errorText(error);
    }
    this.changed();
  }

  get selectedRecord(): InstallationRecord | null {
    return this.records.find((record) => record.target === this.selected) ?? null;
  }

  /** Reads the copies again; with `checkUpdates` the upstream feeds too, and the result is said. */
  async refresh(checkUpdates = false): Promise<void> {
    const run = ++this.listRun;
    this.status = 'loading';
    // A check this reading takes the place of is no longer running: its job goes, or its finally, dropped as stale, would leave it.
    if (this.checkingUpdates && !checkUpdates) this.app.setJob(null);
    this.checkingUpdates = checkUpdates;
    if (checkUpdates) this.app.setJob('Asking the release feeds for the latest versions…');
    this.changed();
    try {
      const [, list] = await Promise.all([this.identify(), api.finderList(checkUpdates)]);
      if (run !== this.listRun) return;
      // Only a check asks the feeds: any other reading keeps what the last check said.
      this.records = checkUpdates ? list.installations : keepLatestVersions(list.installations, this.records);
      this.warnings = list.warnings ?? [];
      if (checkUpdates) {
        this.updateErrors = feedErrorsOfCopies(list.update_errors ?? {}, list.installations);
        this.checkedAt = new Date();
      }
      this.status = 'ready';
      this.error = null;
      if (this.selected && !this.selectedRecord) this.selected = null;
      // What `describe` said may be stale: the selected copy is inspected again.
      this.description = null;
      if (this.selected && this.detailsOpen) void this.describe();
      if (checkUpdates) this.sayUpdates();
    } catch (error) {
      if (run !== this.listRun) return;
      this.status = 'error';
      this.error = errorText(error);
      if (checkUpdates) this.app.report(this.error, true);
    } finally {
      if (run === this.listRun) {
        if (this.checkingUpdates) this.app.setJob(null);
        this.checkingUpdates = false;
      }
      this.changed();
    }
  }

  private sayUpdates(): void {
    const updates = this.records.filter(hasUpdateAvailable).length;
    const failed = Object.keys(this.updateErrors).map((harness) => this.records.find((record) => record.harness === harness)?.display ?? harness);
    const available = `${updates} update${updates === 1 ? '' : 's'} available`;
    if (failed.length > 0) {
      const feeds = `the release feed of ${failed.join(', ')} could not be read`;
      this.app.report(updates > 0 ? `${available}, but ${feeds}` : `Updates not checked: ${feeds}`, true);
    } else {
      this.app.report(updates > 0 ? available : 'Every harness found is up to date');
    }
  }

  /** A copy was chosen: its details open beside the cards. */
  select(target: string): void {
    this.selected = target;
    this.detailsOpen = true;
    this.description = null;
    this.describeError = null;
    this.changed();
    void this.describe();
  }

  setDetailsOpen(open: boolean): void {
    this.detailsOpen = open;
    this.changed();
    if (open && this.selected && !this.description) void this.describe();
  }

  /** Inspects the selected copy (`vago describe`). */
  async describe(): Promise<void> {
    const target = this.selected;
    if (!target) return;
    const run = ++this.describeRun;
    this.describeStatus = 'loading';
    this.changed();
    try {
      const description = await api.finderDescribe(target);
      if (run !== this.describeRun) return;
      this.description = description;
      this.describeStatus = 'ready';
      this.describeError = null;
    } catch (error) {
      if (run !== this.describeRun) return;
      this.describeStatus = 'error';
      this.describeError = errorText(error);
    }
    this.changed();
  }

  /** Takes a missing portable copy out of the list (`vago forget`); scanning its folder lists it again if it comes back. */
  async forget(record: InstallationRecord): Promise<boolean> {
    if (!record.folder) return false;
    try {
      await api.finderForget(record.folder);
    } catch (error) {
      this.app.report(`${record.name} could not be forgotten: ${errorText(error)}`, true);
      return false;
    }
    if (this.selected === record.target) {
      this.selected = null;
      this.description = null;
      this.detailsOpen = false;
    }
    this.app.report(`${record.name} is no longer listed. Scan its folder again if it comes back.`);
    await this.refresh();
    return true;
  }

  /** A scan of `place` found these folders: `vago` registers the portable copies in them, and in the portable folders Mukade's own
   *  scan found there (its walk goes deeper and into folders `vago`'s skips), so they stay listed. A marker it cannot read is said. */
  async register(folders: readonly string[], place: string): Promise<void> {
    if (folders.length === 0) return;
    try {
      const said = scanNotice(await api.finderScan([...folders]), place);
      if (!said) return;
      this.app.report(said.text, said.error);
      if (this.status !== 'idle') await this.refresh();
    } catch (error) {
      this.app.report(`The portable copies in ${place} could not be registered: ${errorText(error)}`, true);
    }
  }
}
