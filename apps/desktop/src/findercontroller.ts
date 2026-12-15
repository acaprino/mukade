// The harness finder's part of the Harnesses page (state, no screen): every copy of a harness `vago list` finds on this computer, the
// one selected and what `vago describe` says of it, the upstream versions when asked, and the registering of the portable copies a
// scanned folder holds. screens/harnesses.tsx draws the copies and screens/installation.tsx the details.

import { api, errorText } from './api.ts';
import type { Controller } from './controller.ts';
import { hasUpdateAvailable, type FinderStartup, type InstallationDescription, type InstallationRecord } from './finder.ts';
import { Store } from './store.ts';

export type LoadStatus = 'idle' | 'loading' | 'ready' | 'error';

export class FinderController extends Store {
  /** The `vago` beside the window, once it has answered `--identity`. */
  startup: FinderStartup | null = null;
  records: readonly InstallationRecord[] = [];
  status: LoadStatus = 'idle';
  error: string | null = null;
  warnings: readonly string[] = [];
  /** Why a harness's upstream feed could not be read, by harness id. */
  updateErrors: Readonly<Record<string, string>> = {};
  checkingUpdates = false;
  selected: string | null = null;
  detailsOpen = false;
  description: InstallationDescription | null = null;
  describeStatus: LoadStatus = 'idle';
  describeError: string | null = null;
  // A later request wins: an answer that comes after it is dropped.
  private listRun = 0;
  private describeRun = 0;

  constructor(private readonly app: Controller) { super(); }

  /** The page was opened: the copies are read once. */
  async show(): Promise<void> {
    if (this.status === 'idle') await this.refresh();
  }

  /** The copies of `harness`, in the order `vago list` gives them. */
  copiesOf(harness: string): InstallationRecord[] {
    return this.records.filter((record) => record.harness === harness && record.status !== 'not_found');
  }

  get selectedRecord(): InstallationRecord | null {
    return this.records.find((record) => record.target === this.selected) ?? null;
  }

  /** Reads the copies again; with `checkUpdates` the upstream feeds too, and the result is said. */
  async refresh(checkUpdates = false): Promise<void> {
    const run = ++this.listRun;
    this.status = 'loading';
    this.checkingUpdates = checkUpdates;
    this.changed();
    try {
      this.startup ??= await api.finderStartup();
      const list = await api.finderList(checkUpdates);
      if (run !== this.listRun) return;
      this.records = list.installations;
      this.warnings = list.warnings ?? [];
      this.updateErrors = list.update_errors ?? {};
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
      if (run === this.listRun) this.checkingUpdates = false;
      this.changed();
    }
  }

  private sayUpdates(): void {
    const updates = this.records.filter(hasUpdateAvailable).length;
    const failed = Object.keys(this.updateErrors).length;
    if (failed > 0) {
      this.app.report(updates > 0
        ? `${updates} update${updates === 1 ? '' : 's'} available, but ${failed} feed${failed === 1 ? '' : 's'} could not be read`
        : `The updates of ${failed} harness${failed === 1 ? '' : 'es'} could not be checked`, true);
    } else {
      this.app.report(updates > 0 ? `${updates} update${updates === 1 ? '' : 's'} available` : 'Every harness found is up to date');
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

  /** A folder was scanned for stores: the portable copies it holds are registered with `vago` too, so they stay listed. */
  async register(folder: string): Promise<void> {
    try {
      const report = await api.finderScan(folder);
      if (report.found.length === 0) return;
      this.app.report(`Registered ${report.added} of ${report.found.length} portable cop${report.found.length === 1 ? 'y' : 'ies'} in ${folder}`);
      if (this.status !== 'idle') await this.refresh();
    } catch (error) {
      this.app.report(`The portable copies in ${folder} could not be registered: ${errorText(error)}`, true);
    }
  }
}
