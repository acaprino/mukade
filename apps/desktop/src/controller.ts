// What the page does with the stores: the installations and their sessions, the folder, the search, the transcript being read, the
// jobs the status row names, and the one dialog that is open. Plain TypeScript with no screen in it: the screens (src/screens) read
// it through `useStore` and ask it for changes, and it tells them when something changed. The chat and the harnesses are the
// controllers of their own (chatcontroller.ts, harnesscontroller.ts); this holds the other two beside the window's state, which
// `state.ts` defines and node tests.

import { focusCurrent } from '@acaprino/sigrid';
import { focusContent } from '@acaprino/sigrid/shell';
import { api, errorText, onCloseBlocked, onFilesDropped } from './api.ts';
import { ChatController } from './chatcontroller.ts';
import { FinderController } from './findercontroller.ts';
import { HarnessController } from './harnesscontroller.ts';
import { createState, currentInstallation, migrateLegacyScanFolders, pathKey, portableFolders, selectedRow, shownTab, visiblePlaces, type HarnessSection, type PluginSection, type ReaderState, type SessionTab, type State, type ViewId } from './state.ts';
import { Store } from './store.ts';
import { Questions } from './questions.ts';
import { home } from './help.ts';
import { toTranscript } from './transcript.ts';
import { clockTime } from './time.ts';
import { ancestors, plural } from './tree.ts';
import type { Exported, Installation, Resumed, SessionRow, Startup, Work } from './types.ts';
import { canStartIn, workCache } from './work.ts';

/** What the one open dialog is. A dialog holds its own form; the controller only says which one is open and what it was opened for. */
export type Dialog =
  | { kind: 'hop'; key: string; id: string; destination?: string }
  | { kind: 'import'; document: string | null; into: string | null }
  | { kind: 'recover' }
  | { kind: 'exported'; exported: Exported }
  | { kind: 'resume'; result: Resumed }
  | { kind: 'start-in'; key: string; row: SessionRow }
  | { kind: 'quick-launch'; harness?: string; target?: string; cwd?: string }
  | { kind: 'keys' }
  | { kind: 'search' }
  | { kind: 'settings' }
  | { kind: 'new-room' }
  | { kind: 'launch' }
  | { kind: 'confirm'; title: string; description: string; confirmLabel: string; destructive?: boolean; run: () => void | Promise<void> };

/** What a notice may carry besides its words: an error stays until it is closed, and Undo takes the action back. */
export interface Say { error?: boolean; undo?: () => void | Promise<void> }

/** The work of the selected session's folder, read once per selection. */
export type WorkRead = { key: string; id: string } & ({ kind: 'loading' } | { kind: 'ready'; work: Work } | { kind: 'error'; message: string });

/** How long the pane waits on a selection before it reads its folder or its conversation: moving down the list reads nothing it does not stop on. */
const WORK_DELAY = 200;
/** How long a palette takes to close and give the focus back. */
const FOCUS_BACK = 150;
/** A live session open in the reader is read again when its file changes, looked at this often. */
const LIVE_MS = 3000;
const SCAN_KEY = 'mukade.scan';
const SANDBOX_MIGRATED_KEY = 'mukade.sandboxes_migrated';

export class Controller extends Store {
  readonly state: State = createState();
  readonly chat: ChatController;
  readonly harnesses: HarnessController;
  readonly finder: FinderController;
  /** The one dialog that is open, or none. */
  dialog: Dialog | null = null;
  /** The work in the selected session's folder. */
  work: WorkRead | null = null;
  /** Says something in a notice (the window sets it: the shell's `useNotify`). */
  notice: (text: string, say?: Say) => void = () => {};
  /** Asks the window to draw the view it is told (its title bar is the shell's). */
  onView: (view: ViewId) => void = () => {};
  /** The transcript is drawn and may take the focus (the reader sets it). */
  focusReader: () => void = () => {};
  focusReaderSearch: () => void = () => {};
  /** The inspector is docked beside the content (the width says so): the details open by themselves. Set by the inspectors once drawn (`useDocked`). */
  docked = true;
  /** The list and the session take turns in one pane (the sessions view sets it). */
  singlePane = false;
  /** The list of sessions takes the focus on its selected row (the list sets it). */
  focusList: () => void = () => {};
  /** The filter of the chat takes the focus (the chat sets it while it is on the page). */
  focusChatFilter: () => void = () => {};
  /** Ctrl+F on the Harnesses page: its filter takes the focus (screens/harnesses.tsx sets it while drawn). */
  focusHarnessFilter: () => void = () => {};
  focusHelp: () => void = () => {};
  helpPage = home;
  helpCommand?: string;
  openTopic?: (location: string, command?: string) => void;
  private beforeHelp: ViewId = 'sessions';
  /** What the keys do to the conversation drawn (the reader sets it while it is on the page). */
  readerKeys: { top(): void; end(): void; by(pixels: number): void } | null = null;
  private startupScan: string[] = [];
  private listing = 0;
  private sessionListing = 0;
  private liveTimer = 0;
  private workToken = 0;
  /** A hop or import cannot start before the write left over from an earlier window was looked at. */
  private writeChecked = false;
  private startupApplied = false;
  private started = false;

  constructor() {
    super();
    this.chat = new ChatController(this);
    this.harnesses = new HarnessController(this);
    this.finder = new FinderController(this);
  }

  // --- the dialog ---------------------------------------------------------------------------------

  // What had the focus when the first dialog opened: a dialog is drawn from state, so nothing gives it back.
  private opener: HTMLElement | null = null;

  open(dialog: Dialog): void {
    if (this.dialog === null && typeof document !== 'undefined') {
      this.opener = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
    }
    this.dialog = dialog;
    this.changed();
  }

  close(): void {
    if (this.dialog === null) return;
    this.dialog = null;
    this.changed();
    const opener = this.opener;
    this.opener = null;
    if (typeof requestAnimationFrame === 'undefined') return;
    // Once the dialog is gone and the window is no longer inert: back to what opened it, else the current row.
    requestAnimationFrame(() => {
      const lost = document.activeElement === null || document.activeElement === document.body;
      if (!lost || this.dialog !== null) return;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
      else if (!focusCurrent()) focusContent();
    });
  }

  /** Asks before something that cannot be taken back; the window draws it as a `ConfirmDialog`. */
  confirm(title: string, description: string, confirmLabel: string, run: () => void | Promise<void>): void {
    this.open({ kind: 'confirm', title, description, confirmLabel, run });
  }

  // --- the status row -----------------------------------------------------------------------------

  /** A state of the window, or a result the page already shows in place (an open dialog, the composer): the status row's text only. */
  summary(text: string, error = false): void {
    this.state.status = text;
    this.state.statusError = error;
    this.changed();
  }

  /** The result of something the person did: a notice (an error stays until it is closed; Undo takes the action back), then the status row until the next one. */
  report(text: string, error = false, undo?: Say['undo']): void {
    this.notice(text, { error, undo });
    this.state.status = text;
    this.state.statusError = error;
    this.changed();
  }

  setJob(label: string | null): void {
    this.state.job = label;
    this.changed();
  }

  // --- start --------------------------------------------------------------------------------------

  /** The first reads: the app's facts, every store, and a write an earlier window left running. */
  async start(): Promise<void> {
    if (this.started) return;
    this.started = true;
    onFilesDropped((paths) => this.dropped(paths));
    onCloseBlocked(() => this.confirm(
      'A hop is still running',
      'Closing now stops the window while it writes. The destination may be left with a session the receipt never reports.',
      'Close the window',
      () => { void api.quit(); },
    ));
    try {
      const startup = await api.startup();
      this.applyStartup(startup);
      if (this.commandLineFailed(startup.cli)) {
        await this.recoverWrite();
        return;
      }
    } catch (error) {
      this.report(errorText(error), true);
    }
    await this.loadInventory();
    await this.recoverWrite();
  }

  private applyStartup(startup: Startup): void {
    if (this.startupApplied) return;
    this.startupApplied = true;
    this.state.defaultTurns = startup.turns;
    this.startupScan = [...startup.scan];
    const storage = typeof localStorage !== 'undefined' ? localStorage : null;
    const { kept, warning } = migrateLegacyScanFolders(storage, SCAN_KEY, SANDBOX_MIGRATED_KEY, startup.migrated_scan, startup.migration_warning);
    const seen = new Set<string>();
    const combined: string[] = [];
    for (const dir of [...startup.scan, ...kept]) {
      const key = pathKey(dir);
      if (!seen.has(key)) {
        seen.add(key);
        combined.push(dir);
      }
    }
    this.state.scan = combined;
    this.programVersion = startup.version;
    if (warning) this.report(warning, true);
  }

  /** Whether the command line cannot be used: the page then says why once, in place of the view, and reads nothing. */
  private commandLineFailed(problem: Startup['cli']): boolean {
    this.state.commandLine = problem ? problem.message : null;
    if (problem) {
      // The row's state, not a second message: the note in the view says why.
      this.state.status = 'Not connected to the command line';
      this.state.statusError = true;
    }
    this.changed();
    return Boolean(problem);
  }

  /** «Retry» of that note: the window asks for the command line again, and reads the stores once it answers. */
  async retryCommandLine(): Promise<void> {
    this.writeChecked = false;
    try {
      const startup = await api.startup();
      this.applyStartup(startup);
      if (this.commandLineFailed(startup.cli)) return;
    } catch (error) {
      this.state.commandLine = errorText(error);
      this.changed();
      return;
    }
    await this.loadInventory();
    await this.recoverWrite();
  }

  /** The version of the program, for About. */
  programVersion = '';

  /** The write that the window of an earlier run left running is shown again, so that no new write starts before it is told. */
  private async recoverWrite(): Promise<void> {
    try {
      const current = await api.writeStatus();
      if (current) {
        if (current.status === 'running') this.setJob(`${current.kind === 'import' ? 'Import' : 'Hop'} in progress…`);
        this.open({ kind: 'recover' });
      }
    } catch (error) {
      this.report(errorText(error), true);
    } finally {
      this.writeChecked = true;
      this.changed();
    }
  }

  /** Whether a hop or import may start. */
  get canWrite(): boolean { return this.writeChecked && this.state.commandLine === null; }

  /**
   * A write whose outcome is unknown waits until the person says they checked its destination (Rust keeps it until then, and
   * answers every new hop or import with it). The write dialog sets it; while it is set, a new hop or import opens that write again.
   */
  writeUnknown = false;

  /** Opens the dialog of a new write, or the unknown one that is still waiting. */
  private openWrite(dialog: Dialog): void {
    if (!this.canWrite) return;
    this.open(this.writeUnknown ? { kind: 'recover' } : dialog);
  }

  /** A document dropped on the window opens the import dialog with it. */
  private dropped(paths: string[]): void {
    if (this.dialog !== null) return;
    const document = paths.find((path) => path.toLowerCase().endsWith('.json'));
    if (!document) { this.report('Drop a mukade document (.json) to import it.', true); return; }
    if (this.state.job) { this.report('A job is running: drop the document again when it ends.', true); return; }
    this.importDocument(document);
  }

  // --- views --------------------------------------------------------------------------------------

  get view(): ViewId { return this.state.view; }

  switchView(view: ViewId): void {
    if (this.state.view === view) return;
    if (view === 'help') this.beforeHelp = this.state.view;
    this.state.view = view;
    this.onView(view);
    this.changed();
    this.keepFocus();
  }

  /** What had the focus left the page or is out of sight: once the new content is drawn, the focus goes to the conversation or the row
   *  of the list, else to the content of the view. */
  private keepFocus(): void {
    if (typeof requestAnimationFrame === 'undefined') return;
    const lost = () => { const at = document.activeElement; return at === null || at === document.body || !at.checkVisibility(); };
    requestAnimationFrame(() => requestAnimationFrame(() => {
      if (this.dialog !== null || !lost()) return;
      if (this.state.view === 'sessions') { this.focusReader(); if (lost()) this.focusList(); }
      if (lost()) focusContent();
    }));
  }

  toggleHelp(): void {
    this.chooseView(this.state.view === 'help' ? this.beforeHelp : 'help');
  }

  /** The window's own choice of a view, from its title bar or its palette. */
  chooseView(view: ViewId): void {
    this.switchView(view);
    if (view === 'harnesses') { void this.harnesses.show(); void this.finder.show(); }
  }

  // --- loading ------------------------------------------------------------------------------------

  /** Read every store again, with every folder scanned so far (`state.scan`). */
  /** Reads every store again. `keepStatus`: the status row keeps the result it says (a write that was just done). */
  async loadInventory(keepStatus = false): Promise<void> {
    const state = this.state;
    const ticket = ++this.listing;
    state.inventoryRead = { kind: 'loading' };
    this.setJob(state.scan.length ? `Scanning ${state.scan.join(', ')} for installations…` : 'Reading every store…');
    try {
      const list = await api.installations(state.scan);
      if (ticket !== this.listing) return; // a newer reload replaced this one
      const before = new Set(state.installations.map((item) => item.key));
      state.inventoryRead = { kind: 'ready' };
      state.installations = list.installations;
      const sessions = list.installations.reduce((sum, item) => sum + item.count, 0);
      state.counts = `${plural(list.installations.length, 'installation', 'installations')} · ${plural(sessions, 'session', 'sessions')}`;
      const notes = list.scans.filter((scan) => scan.added || scan.stopped_early)
        .map((scan) => `${scan.added} installation(s) in ${scan.dir}${scan.stopped_early ? ' (the scan stopped early: depth or folder budget)' : ''}`);
      const errors = list.installations.filter((item) => item.error).length;
      if (errors) notes.push(`${plural(errors, 'store', 'stores')} could not be read`);
      this.setJob(null);
      if (!keepStatus) this.summary(notes.join(' · ') || 'Ready');
      const added = list.installations.find((item) => item.scanned && !before.has(item.key) && before.size > 0);
      const keep = list.installations.some((item) => item.key === state.installation);
      const first = added?.key ?? (keep ? state.installation! : list.installations.find((item) => item.count > 0)?.key ?? list.installations[0]?.key);
      if (first !== undefined) await this.pickInstallation(first, true);
      else {
        ++this.sessionListing;
        state.installation = null;
        state.sessionsRead = { kind: 'ready' };
        state.rows = [];
        state.folder = null;
        state.collapsed.clear();
        this.select(null);
      }
    } catch (error) {
      if (ticket !== this.listing) return;
      this.setJob(null);
      const message = `Reading the stores failed: ${errorText(error)}`;
      state.inventoryRead = { kind: 'error', message };
      this.report(message, true);
    }
    this.changed();
  }

  async pickInstallation(key: string, keepSelection = false): Promise<boolean> {
    const state = this.state;
    if (!state.installations.some((item) => item.key === key)) return false;
    const ticket = ++this.sessionListing;
    const changed = key !== state.installation;
    const previousError = state.sessionsRead.kind === 'error' ? state.sessionsRead.message : null;
    state.installation = key;
    if (changed) {
      state.folder = null;
      state.collapsed.clear();
      state.rows = [];
      this.select(null);
    }
    // The person asked for the installation, not for a reload of it: its list.
    if (changed || !keepSelection) state.sessionOpen = false;
    state.sessionsRead = { kind: 'loading' };
    this.changed();
    try {
      const rows = await api.sessions(key);
      if (ticket !== this.sessionListing) return false;
      const reader = state.reader;
      state.rows = rows;
      state.searchHits = undefined;
      state.sessionsRead = { kind: 'ready' };
      if (state.statusError && state.status === previousError) this.summary('Ready');
      // A filter by meaning is ranked again over the new rows: until then it moves no selection that still exists.
      if (!rows.some((row) => row.id === state.selected)) this.keepSelected();
      // What the pane shows is read again too.
      const row = selectedRow(state);
      if (row?.unreadable) this.dropReader();
      else if (row && state.reader === reader && (reader || state.sessionTab !== 'overview')) void this.openReader(reader?.turns, { focus: false });
    } catch (error) {
      if (ticket !== this.sessionListing) return false;
      const message = errorText(error);
      state.sessionsRead = { kind: 'error', message };
      state.rows = [];
      this.select(null);
      this.report(message, true);
    }
    this.changed();
    return state.sessionsRead.kind === 'ready';
  }

  pickFolder(cwd: string | null): void {
    this.state.folder = cwd;
    this.state.sessionOpen = false;
    this.keepSelected();
    this.changed();
  }

  /** The selection moves to `id`, and the pane with it: a conversation that was shown gives its place to the one of the new session,
   *  read once the selection rests on it and without taking the focus. */
  private select(id: string | null): void {
    const state = this.state;
    if (state.selected === id && (!state.reader || state.reader.id === id)) return;
    state.selected = id;
    this.dropReader();
    if (state.sessionTab === 'overview') return;
    state.sessionTab = 'conversation';
    if (id !== null && !selectedRow(state)?.unreadable) void this.openReader(state.defaultTurns, { focus: false, delay: WORK_DELAY });
  }

  /** The selection, if the list still shows it, else the first row it shows. */
  private keepSelected(): void {
    const places = visiblePlaces(this.state);
    if (!places.some((place) => place.row.id === this.state.selected)) this.select(places[0]?.row.id ?? null);
  }

  /** The search of the list: the text typed, and a selection that is still in the list. */
  setQuery(query: string): void {
    const state = this.state;
    state.query = query;
    state.searchHits = undefined;
    this.keepSelected();
    this.changed();
  }

  showSessionHits(rows: SessionRow[], query: string, indices: number[]): void {
    const state = this.state;
    if (rows !== state.rows || query !== state.query) return;
    const ids = indices.map(i => rows[i].id);
    state.searchHits = new Set(ids);
    const visible = new Set(visiblePlaces(state).map(place => place.row.id));
    if (!state.selected || !visible.has(state.selected)) this.select(ids.find(id => visible.has(id)) ?? null);
    this.changed();
  }

  pickSession(id: string): void {
    if (this.state.selected === id) return;
    this.select(id);
    this.changed();
  }

  /** The tree opened or closed branches: the ones it no longer lists as open are folded. */
  setCollapsed(collapsed: Set<string>): void {
    this.state.collapsed = collapsed;
    this.changed();
  }

  /** Where the list and the session take turns: the session, or the list again with the focus on its row. */
  setSessionOpen(open: boolean): void {
    this.state.sessionOpen = open;
    this.changed();
    if (!open) queueMicrotask(() => this.focusList());
  }

  setHarnessSection(section: HarnessSection): void {
    this.state.harnessSection = section;
    this.changed();
  }

  setPluginSection(section: PluginSection): void {
    this.state.pluginSection = section;
    this.changed();
  }

  /** Show `id` of installation `key` in the tree (after a hop, or from a chat member). */
  async revealSession(key: string, id: string, reload: boolean): Promise<boolean> {
    const state = this.state;
    this.switchView('sessions');
    if (reload) await this.loadInventory();
    if (!await this.pickInstallation(key)) return false;
    if (!state.rows.some((row) => row.id === id)) { this.report(`${id} is not listed in ${currentInstallation(state)?.label}`, true); return false; }
    state.folder = null;
    state.query = '';
    state.searchHits = undefined;
    for (const parent of ancestors(state.rows, id)) state.collapsed.delete(parent);
    this.select(id);
    state.sessionOpen = true;
    this.changed();
    return true;
  }

  // --- details ------------------------------------------------------------------------------------

  /** Reads the work of the selected session's folder (once per selection; a folder read a moment ago is not read again). */
  readWork(key: string, row: SessionRow): void {
    if (this.work && this.work.key === key && this.work.id === row.id) return;
    const token = ++this.workToken;
    const folder = row.cwd ?? '';
    const cached = workCache.get(folder, Date.now());
    if (cached) {
      this.work = { key, id: row.id, kind: 'ready', work: cached };
      return;
    }
    this.work = { key, id: row.id, kind: 'loading' };
    const settle = (next: { kind: 'ready'; work: Work } | { kind: 'error'; message: string }): void => {
      // The selection moved on: this answer is for a row no longer shown.
      if (this.workToken !== token) return;
      if (next.kind === 'ready') workCache.set(folder, next.work, Date.now());
      this.work = { key, id: row.id, ...next };
      this.changed();
    };
    setTimeout(() => {
      if (this.workToken !== token) return;
      api.work(key, row.id).then((work) => settle({ kind: 'ready', work }), (error) => settle({ kind: 'error', message: errorText(error) }));
    }, WORK_DELAY);
  }

  /** The selection has no folder: no work to read. */
  forgetWork(): void {
    this.workToken += 1;
    this.work = null;
  }

  // --- reader -------------------------------------------------------------------------------------

  /** What was asked about each session, for as long as the window is open: moving through the list loses no draft and no answer. */
  private readonly threads = new Map<string, Questions>();

  private thread(key: string, id: string): Questions {
    const name = `${key}/${id}`;
    const thread = this.threads.get(name) ?? new Questions();
    this.threads.set(name, thread);
    return thread;
  }

  /** Reads the conversation of the selected session. `delay`: once the selection has rested for that long; `focus`: the conversation takes the
   *  focus, and its tab the place of the overview; `fresh`: from the store, not from the copy the backend holds. */
  async openReader(turns = this.state.defaultTurns, { focus = true, delay = 0, fresh = false } = {}): Promise<void> {
    const state = this.state;
    const row = selectedRow(state);
    const key = state.installation;
    if (!row || key === null) return;
    if (row.unreadable) { this.report(`${row.id} cannot be read: ${row.unreadable}`, true); return; }
    const last = state.reader?.key === key && state.reader.id === row.id ? state.reader : null;
    // The same session read again keeps what was read until the new answer comes.
    const mine: ReaderState = { key, id: row.id, transcript: last?.transcript ?? null, turns, reading: true, questions: this.thread(key, row.id), rawEntry: last?.rawEntry ?? null, raw: last?.raw ?? null, error: null };
    state.reader = mine;
    const at = () => typeof document === 'undefined' ? null : document.activeElement;
    let from = at();
    let settled = false;
    // The palette that gave the command closes and gives the focus back first: only what takes it afterwards is the person's.
    if (focus) setTimeout(() => { settled = true; if (!from?.checkVisibility()) from = at(); }, FOCUS_BACK);
    if (focus && state.sessionTab === 'overview') state.sessionTab = 'conversation';
    this.changed();
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    if (state.reader !== mine) return;
    let stamp: string | null = null;
    try {
      // A live session is followed from the file as it was before this read: what is written from then on is read at the next look.
      if (row.live) {
        stamp = await api.sessionStamp(key, row.id).catch(() => null);
        if (state.reader !== mine) return;
      }
      const transcript = toTranscript(await api.transcript(key, row.id, turns, fresh || Boolean(row.live)), row.title ?? row.id);
      // An older read (the same session at another turn limit, say) must not replace a newer one.
      if (state.reader !== mine) return;
      mine.transcript = transcript;
      if (state.statusError) this.summary('Ready');
    } catch (error) {
      if (state.reader !== mine) return;
      mine.error = errorText(error);
      this.summary(`Read failed: ${mine.error}`, true);
    }
    mine.reading = false;
    this.changed();
    // Once it is drawn, unless the person has moved to something else while it was read (the filter of the list, a dialog).
    if (focus) setTimeout(() => {
      const now = at();
      const waited = !settled || now === from || now === null || now === document.body || !now.checkVisibility()
        || (!from?.checkVisibility() && !now.matches('input, textarea, [contenteditable]'));
      if (waited && this.dialog === null) this.focusReader();
    });
    this.watchLive(mine, stamp);
  }

  /** A live session open in the reader is read again when its file changes, looked at every 3 s. The reader keeps its place. */
  private watchLive(mine: ReaderState, stamp: string | null): void {
    window.clearInterval(this.liveTimer);
    this.liveTimer = 0;
    if (!selectedRow(this.state)?.live || mine.error) return;
    let reading = false;
    this.liveTimer = window.setInterval(async () => {
      if (this.state.reader !== mine) { window.clearInterval(this.liveTimer); return; }
      if (reading || document.hidden || this.state.view !== 'sessions' || shownTab(this.state) !== 'conversation') return;
      reading = true;
      try {
        const now = await api.sessionStamp(mine.key, mine.id).catch(() => null);
        if (now === null || this.state.reader !== mine) return;
        if (stamp === null || now === stamp) { stamp = now; return; }
        stamp = now;
        const transcript = toTranscript(await api.transcript(mine.key, mine.id, mine.turns, true), mine.transcript?.title ?? mine.id);
        if (this.state.reader !== mine) return;
        mine.transcript = transcript;
        this.summary(`Live: read again at ${clockTime(new Date().toISOString())}, ${transcript.total_turns} turns`);
      } catch {
        // The next look tries again.
      } finally {
        reading = false;
      }
    }, LIVE_MS);
  }

  private dropReader(): void {
    if (!this.state.reader) return;
    this.state.reader = null;
    window.clearInterval(this.liveTimer);
    this.liveTimer = 0;
  }

  /** Enter or a double press on a session, or «Open conversation»: its conversation, with the focus in it. One that cannot be read shows why. */
  openSession(): void {
    const state = this.state;
    state.sessionOpen = true;
    if (selectedRow(state)?.unreadable) { this.changed(); return; }
    state.sessionTab = 'conversation';
    const shown = Boolean(state.reader?.transcript);
    void this.openReader(state.reader?.turns, { focus: !shown, fresh: true });
    // Turns already read are there at once, once they are drawn; the new ones join them.
    if (shown) setTimeout(() => this.focusReader());
  }

  /** D: the overview, or the conversation when the overview is shown. */
  toggleOverview(): void {
    const state = this.state;
    const shown = shownTab(state) === 'overview' && (!this.singlePane || state.sessionOpen);
    if (this.singlePane) state.sessionOpen = true;
    this.setTab(shown ? 'conversation' : 'overview');
    this.changed();
  }

  async toggleTurns(): Promise<void> {
    const state = this.state;
    if (!state.reader) return;
    await this.openReader(state.reader.turns === 0 ? Math.max(1, state.defaultTurns) : 0, { focus: false });
  }

  /** The person chose a tab of the session: the ones about its conversation read it the first time. */
  setTab(tab: SessionTab): void {
    const state = this.state;
    if (tab !== 'overview' && (!selectedRow(state) || selectedRow(state)!.unreadable)) return;
    if (state.sessionTab === tab && (tab === 'overview' || state.reader)) return;
    state.sessionTab = tab;
    if (tab !== 'overview' && !state.reader) void this.openReader(state.defaultTurns, { focus: false });
    this.changed();
    this.keepFocus();
  }

  async showRaw(entryId: string): Promise<void> {
    const reader = this.state.reader;
    if (!reader) return;
    this.state.sessionTab = 'raw';
    reader.rawEntry = entryId;
    reader.raw = null;
    this.changed();
    this.keepFocus();
    let records: unknown[];
    try {
      const index = reader.transcript?.entries.find((entry) => entry.id === entryId)?.index ?? 0;
      const page = await api.raw(reader.key, reader.id, index, 1);
      records = page.items[0]?.raw ?? [];
    } catch (error) {
      records = [{ error: errorText(error) }];
    }
    // The session may have been read again meanwhile.
    const now = this.state.reader;
    if (now?.key !== reader.key || now.id !== reader.id || now.rawEntry !== entryId) return;
    now.raw = records;
    this.changed();
  }

  // --- actions on the selected session ------------------------------------------------------------

  reviewHop(key: string, id: string, destination: string): void {
    this.openWrite({ kind: 'hop', key, id, destination });
  }

  startHop(): void {
    const state = this.state;
    const row = selectedRow(state);
    if (!row || state.installation === null) { this.report('No session selected', true); return; }
    if (row.unreadable) { this.report(`${row.id} cannot be read: ${row.unreadable}`, true); return; }
    this.openWrite({ kind: 'hop', key: state.installation, id: row.id });
  }

  async exportSelected(saveAs: boolean): Promise<void> {
    const state = this.state;
    const row = selectedRow(state);
    const installation = currentInstallation(state);
    if (!row || !installation) { this.report('No session selected', true); return; }
    let to: string | undefined;
    if (saveAs) {
      const picked = await api.pick('save', `${installation.harness}-${row.id.replace(/[^A-Za-z0-9._-]/g, '_')}.json`).catch((error) => { this.report(errorText(error), true); return null; });
      if (!picked) return;
      to = picked;
    }
    this.setJob(`Exporting ${row.title ?? row.id}…`);
    try {
      const exported = await api.export(installation.key, row.id, to);
      state.lastExport = exported.path;
      this.setJob(null);
      this.report(`Exported ${plural(exported.messages, 'message', 'messages')} → ${exported.path}`);
      this.open({ kind: 'exported', exported });
    } catch (error) {
      this.setJob(null);
      this.report(`Export failed: ${errorText(error)}`, true);
    }
  }

  importDocument(document: string | null = this.state.lastExport): void {
    this.openWrite({ kind: 'import', document, into: this.state.installation });
  }

  startIn(row: SessionRow | undefined = selectedRow(this.state)): void {
    const key = this.state.installation;
    if (!row || key === null || !canStartIn(row)) return;
    this.open({ kind: 'start-in', key, row });
  }

  async resume(key: string, id: string): Promise<void> {
    this.setJob('Opening a terminal…');
    try {
      const result = await api.resume(key, id);
      this.setJob(null);
      if (result.refusal) {
        // The backend sends the command that continues it instead, as data.
        this.open({ kind: 'resume', result });
        this.report('Resume refused: Mukade cannot open this session in a terminal');
      } else {
        this.report(`Resume → ${result.command.join(' ')}${result.cwd ? `  (in ${result.cwd})` : ''}`);
      }
    } catch (error) {
      this.setJob(null);
      this.report(`Resume failed: ${errorText(error)}`, true);
    }
  }

  // --- folders and stores scanned -----------------------------------------------------------------

  private keepFolders(): void {
    const startupKeys = new Set(this.startupScan.map(pathKey));
    try { localStorage.setItem(SCAN_KEY, JSON.stringify(this.state.scan.filter((dir) => !startupKeys.has(pathKey(dir))))); } catch { /* private window: not kept */ }
  }

  /** Keeps these folders or stores, then reads every store again. */
  async addFolders(dirs: string[]): Promise<void> {
    const seen = new Set(this.state.scan.map(pathKey));
    for (const dir of dirs) {
      const key = pathKey(dir);
      if (!seen.has(key)) {
        seen.add(key);
        this.state.scan.push(dir);
      }
    }
    this.keepFolders();
    await this.loadInventory();
  }

  async forgetFolder(dir: string): Promise<void> {
    const key = pathKey(dir);
    this.state.scan = this.state.scan.filter((one) => pathKey(one) !== key);
    this.keepFolders();
    await this.loadInventory();
  }

  async scanFolder(): Promise<void> {
    const dir = await api.pick('folder').catch((error) => { this.report(errorText(error), true); return null; });
    if (!dir) return;
    // Mukade's own walk names the portable folders it holds, which `vago` registers with its own walk of `dir`.
    const scanned = await api.scanFolder(dir).catch(() => null);
    await this.addFolders([dir]);
    await this.finder.register([dir, ...portableFolders(scanned?.found ?? [])], dir);
  }

  /** R: every store again, and on the Harnesses page the binaries and the copies too. */
  reload(): void {
    void this.loadInventory();
    if (this.state.view === 'harnesses') { void this.harnesses.refresh(); void this.finder.refresh(); }
  }

  /** The installations a harness page lists, for the screens that need them. */
  get installations(): Installation[] { return this.state.installations; }
}
