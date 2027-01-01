import type { Entry, Operation, Review } from './maintenance.ts';
// The commands of src-tauri/src/main.rs, typed. Outside Tauri (the browser at `npm run dev`) the
// same calls answer from `mock.ts`, so every view can be seen without stores.

import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { listen } from '@tauri-apps/api/event';
import type { CopyList, FinderStartup, ForgetReport, InstallationDescription, ScanReport } from './finder.ts';
import type {
  ChatEvent, ChatStatus, CmdError, Exported, FolderScan, HandedOff, HandoffOptions, HarnessView, HopArgs, HopOptions, InstallationList, Stated,
  Member, Page, RawPage, WriteOperation, Resumed, Room, SessionRow, Startup, TranscriptView, Work,
} from './types.ts';

export const inTauri = typeof (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== 'undefined';

type Mock = (command: string, args?: Record<string, unknown>) => Promise<unknown>;
let mock: Promise<Mock> | null = null;

export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return tauriInvoke<T>(command, args);
  // The mock is a development aid: a production build leaves it out.
  if (!import.meta.env.DEV) throw { kind: 'failed', message: 'Mukade runs inside its desktop window' } satisfies CmdError;
  mock ??= import('./mock.ts').then((module) => module.answer);
  return (await mock)(command, args) as Promise<T>;
}

/** The message of whatever a command threw. */
export function errorText(error: unknown): string {
  if (error && typeof error === 'object' && 'message' in error) return String((error as CmdError).message);
  return String(error);
}

export function errorKind(error: unknown): CmdError['kind'] | null {
  return error && typeof error === 'object' && 'kind' in error ? (error as CmdError).kind : null;
}

export const api = {
  startup: () => invoke<Startup>('startup'),
  /** Every standard store, then what each folder in `scan` holds: pass every folder scanned so far. */
  installations: (scan: string[]) => invoke<InstallationList>('installations', { scan }),
  sessions: (installation: string) => invoke<SessionRow[]>('sessions', { installation }),
  /** `fresh` reads the session again instead of drawing the copy the window holds (a live session). */
  transcript: (installation: string, id: string, turns: number, fresh = false) => invoke<TranscriptView>('transcript', { installation, id, turns, fresh }),
  askSession: (harness: string, prompt: string) =>
    invoke<{ text: string; model: string | null; duration_ms: number; leftover: string | null }>('ask_session', { harness, prompt }),
  /** The session's file as it is now (size and modified time); null when it cannot be looked at. */
  sessionStamp: (installation: string, id: string) => invoke<string | null>('session_stamp', { installation, id }),
  /** Native records of the session's entries `offset` to `offset + limit` (at most 200). */
  raw: (installation: string, id: string, offset: number, limit: number) => invoke<RawPage>('raw', { installation, id, offset, limit }),
  writeStatus: () => invoke<WriteOperation | null>('write_status'),
  acknowledgeWrite: (id: number, checkedDestination = false) => invoke<void>('acknowledge_write', { id, checkedDestination }),
  hopOptions: (source: string, id: string) => invoke<HopOptions>('hop_options', { source, id }),
  hop: (args: HopArgs) => invoke<WriteOperation>('hop', { args }),
  export: (installation: string, id: string, to?: string) => invoke<Exported>('export', { installation, id, to }),
  import: (document: string, into: string, prompt?: string, stated: Stated = {}) => invoke<WriteOperation>('import', {
    document, into, prompt, cwd: stated.cwd, model: stated.model, modelProvider: stated.model_provider, destVersion: stated.dest_version,
  }),
  resume: (installation: string, id: string) => invoke<Resumed>('resume', { installation, id }),
  /** The git work in the session's folder, read-only. */
  work: (installation: string, id: string) => invoke<Work>('work', { installation, id }),
  handoffOptions: (installation: string, id: string) => invoke<HandoffOptions>('handoff_options', { installation, id }),
  /** Saves the note and starts the destination's harness on it, in a new terminal. */
  handoff: (installation: string, id: string, dest: string, note: string) => invoke<HandedOff>('handoff', { installation, id, dest, note }),
  pick: (kind: 'open' | 'save' | 'folder' | 'project', name?: string) => invoke<string | null>('pick', { kind, name }),
  chatStatus: () => invoke<ChatStatus>('chat_status'),
  chatRooms: (cursor?: string) => invoke<Page<Room>>('chat_rooms', { cursor }),
  chatMembers: (roomId: string) => invoke<Page<Member>>('chat_members', { roomId }),
  chatLedger: (roomId: string, opts: { cursor?: string; since?: string; text?: string } = {}) =>
    invoke<Page<ChatEvent>>('chat_ledger', { roomId, ...opts }),
  /** One write as the room's host: open, close, reopen, delete, join, rejoin, leave, send, set_role, retire. `args`
   *  are the service's own, `request_id` included. */
  chatWrite: <T = Record<string, unknown>>(operation: string, args: Record<string, unknown>) => invoke<T>('chat_write', { operation, args }),
  /** Start the chat service; `port` 0: on a free port, for a service whose port another program took. */
  chatStart: (port?: number) => invoke<unknown>('chat_start', { port }),
  chatStop: () => invoke<unknown>('chat_stop'),
  /** Run an agent in a room in a new terminal; answers the command it runs. */
  chatLaunch: (harness: string, room: string, role: string, listen: number, cwd?: string, waitForMention = false) =>
    invoke<string[]>('chat_launch', { harness, room, role, listen, cwd, waitForMention }),
  harnessInventory: () => invoke<HarnessView[]>('harness_inventory'),
  /** The folders a system scan reads, one at a time. */
  systemRoots: () => invoke<string[]>('system_roots'),
  scanFolder: (dir: string) => invoke<FolderScan>('scan_folder', { dir }),
  /** The harness finder beside the window (`vago --identity`). */
  finderOperation: (operation: Operation) => invoke<Review>('finder_operation', { operation }),
  finderHistory: () => invoke<{ entries: Entry[] }>('finder_history'),
  finderRun: (target: string, launch?: { harness: string; cwd: string; flags: string[] }) =>
    invoke<void>('finder_run', { target, launch }),
  finderStartup: () => invoke<FinderStartup>('finder_startup'),
  /** Every copy of a harness on this computer (`vago list`); `checkUpdates` reads the upstream feeds too. */
  finderList: (checkUpdates = false) => invoke<CopyList>('finder_list', { checkUpdates }),
  finderDescribe: (target: string) => invoke<InstallationDescription>('finder_describe', { target }),
  /** Registers the portable copies under each folder (`vago scan`). */
  finderScan: (folders: string[]) => invoke<ScanReport>('finder_scan', { folders }),
  /** Takes a registered portable folder out of the list (`vago forget`): a deleted or moved copy is otherwise listed as missing. */
  finderForget: (folder: string) => invoke<ForgetReport>('finder_forget', { folder }),
  quit: () => invoke<void>('quit'),
};

/** Files dropped on the window (paths), in Tauri only: the WebView keeps them from the page. */
export function onFilesDropped(handler: (paths: string[]) => void): void {
  if (!inTauri) return;
  void getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === 'drop') handler(event.payload.paths);
  });
}

/** The window refused to close while a hop or import ran. */
export function onCloseBlocked(handler: () => void): void {
  if (inTauri) void listen('close-blocked', handler);
}
