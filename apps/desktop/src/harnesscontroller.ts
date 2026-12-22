// The harnesses page (state, no screen): every harness with its binary, version and standard store; the other installations found for
// it (Vago portable copies and custom stores); a scan of the whole computer, one folder at a time, whose portable copies `vago`
// registers. screens/harnesses.tsx draws it.

import { api, errorText } from './api.ts';
import type { Controller } from './controller.ts';
import { collectScannedTargets, portableFolders } from './state.ts';
import { Store } from './store.ts';
import type { Found, HarnessView } from './types.ts';

export interface ScanState { root: string; done: number; total: number; found: number }

export class HarnessController extends Store {
  inventory: HarnessView[] | null = null;
  error: string | null = null;
  reading = false;
  scan: ScanState | null = null;
  private stopped = false;
  private refreshing: Promise<void> | null = null;

  private readonly app: Controller;
  constructor(app: Controller) { super(); this.app = app; }

  /** The page was opened: it reads the binaries once. */
  async show(): Promise<void> {
    if (this.refreshing) { await this.refreshing; return; }
    if (!this.inventory) await this.refresh();
  }

  /** Reads the binaries and versions again. */
  async refresh(): Promise<void> {
    if (this.refreshing) return this.refreshing;
    this.reading = true;
    this.changed();
    const run = (async () => {
      try {
        this.inventory = await api.harnessInventory();
        this.error = null;
      } catch (error) {
        this.error = errorText(error);
      } finally {
        this.reading = false;
        this.refreshing = null;
      }
      this.changed();
    })();
    this.refreshing = run;
    return run;
  }

  /** Every folder of the home and of every drive, one at a time, through `mukade::detect`. */
  async scanComputer(): Promise<void> {
    if (this.scan) return;
    if (!this.inventory) await this.show();
    let roots: string[];
    try {
      roots = await api.systemRoots();
    } catch (error) {
      this.app.report(`The system scan could not start: ${errorText(error)}`, true);
      return;
    }
    this.stopped = false;
    this.scan = { root: '', done: 0, total: roots.length, found: 0 };
    const foundItems: Found[] = [];
    const standardStores = this.inventory?.map((one) => one.store) ?? [];
    let truncated = 0;
    for (const root of roots) {
      if (this.stopped) break;
      this.scan.root = root;
      this.changed();
      try {
        const result = await api.scanFolder(root);
        if (result.truncated) truncated += 1;
        foundItems.push(...result.found);
        this.scan.found = collectScannedTargets(foundItems, standardStores, this.app.state.scan).targets.length;
      } catch {
        // A folder that cannot be read is skipped.
      }
      this.scan.done += 1;
    }
    const stopped = this.stopped;
    const done = this.scan.done;
    this.scan = null;
    this.changed();
    const { targets, fresh } = collectScannedTargets(foundItems, standardStores, this.app.state.scan);
    if (fresh.length) await this.app.addFolders(fresh);
    await this.app.finder.register(portableFolders(foundItems), 'the folders scanned');
    this.app.report(`System scan ${stopped ? 'stopped' : 'done'}: ${targets.length} installation${targets.length === 1 ? '' : 's'} outside the standard stores in ${done} folder${done === 1 ? '' : 's'}${fresh.length ? `, ${fresh.length} new` : ''}${truncated ? `; ${truncated} folder${truncated === 1 ? '' : 's'} too large to read whole` : ''}`);
    this.changed();
  }

  stopScan(): void {
    this.stopped = true;
    this.changed();
  }

  /** A kept folder is forgotten at once, and the notice has Undo: it keeps the folder again. */
  async forgetFolder(dir: string): Promise<void> {
    await this.app.forgetFolder(dir);
    this.app.report(`Forgot the folder ${dir}`, false, () => this.app.addFolders([dir]));
  }
}
