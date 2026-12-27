// The chat rooms (spec 2026-11-16, layer A): the state of the room the window shows, read through the running service only, polled
// every 3 s while the chat is shown, and the writes the window makes as the room's host. Rooms on the left (the sidebar), the room in
// three views of the same events (conversation, swarm, replay) with one selected event and one filter, members and the instructions leads gave
// on the right (the inspector), and under the room a composer. The window starts and stops the service and launches agents; it joins a
// room only when asked to, and never as worker or observer. Plain TypeScript with no screen in it: screens/chat*.tsx draw it.

import { api, errorKind, errorText } from './api.ts';
import {
  GROUPS, ROOM_ROLES, canManage, canReceive, commandLine, memberNameRefusal, memberState, mergeEvents, passes, recipientRefusal, requestId,
  roomNameRefusal, roomNamed, sendRefusal, serviceError, unansweredMentions,
  type Filter, type Group,
} from './chatmodel.ts';
import type { Controller } from './controller.ts';
import { SearchScope, eventDocument } from './search/client.ts';
import { Store } from './store.ts';
import type { ChatEvent, ChatStatus, Joined, Member, Room } from './types.ts';

export const POLL_MS = 3000;
const MAX_PAGES = 20;
export const CHAT_VIEWS = ['feed', 'swarm', 'graph'] as const;
export type ChatViewId = (typeof CHAT_VIEWS)[number];
/** What the replay steps through: one event a second. */
const PLAY_MS = 1000;

/** The harnesses a launch runs: the command line's (`LAUNCHABLE` in src/serve/chat.rs), every one with a chat adapter. */
export const HARNESSES = [
  ['claude_code', 'Claude Code'], ['codex', 'Codex'], ['opencode', 'OpenCode'], ['pi', 'Pi'], ['deepseek_harness', 'DeepSeek Harness'],
  ['hermes', 'Hermes'], ['antigravity', 'Antigravity'],
] as const;
export const ROLES = ROOM_ROLES.map(([id, label]) => [id, label] as const);

/** The window's member in a room: the handle it writes with, kept across restarts. */
export interface Mine { member_id: string; handle: string; name: string; role: string; /** When it joined (ms). */ at?: number }
/** What is being written in a room, kept across rooms and restarts. */
export interface Draft { text: string; to: string[] }

/** A failure as the person reads it: the service's message, without its code. */
const said = (error: unknown): string => serviceError(errorText(error)).text;

function load<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}
function save(key: string, value: unknown): void {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* private window: kept until it closes */ }
}

type ChatApp = Pick<Controller, 'report' | 'summary' | 'switchView' | 'confirm'>;

export class ChatController extends Store {
  status: ChatStatus | null = null;
  rooms: Room[] = [];
  room: string | null = null;
  members: Member[] = [];
  events: ChatEvent[] = [];
  unanswered = new Map<string, ChatEvent>();
  private search = new SearchScope();
  private documents?: ReturnType<typeof eventDocument>[];
  private hits?: Set<string>;
  textInput = '';
  searching = false;
  kinds: Group[] = [...GROUPS];
  /** The members the filter keeps; none: all of them. */
  only: string[] = [];
  view: ChatViewId = ((stored: string) => (CHAT_VIEWS as readonly string[]).includes(stored) ? stored as ChatViewId : 'feed')(load('mukade.chat.view', 'feed'));
  /** The event picked in each room; none: the newest, followed as events arrive. */
  picked = new Map<string, string>();
  openMember: string | null = null;
  /** The members of the inspector: the person's choice, or null for what the width says (docked: shown; a drawer: closed). */
  membersOpen: boolean | null = null;
  mine: Record<string, Mine> = load('mukade.chat.members', {});
  drafts: Record<string, Draft> = load('mukade.chat.drafts', {});
  busy: string | null = null;
  /** Why the last write failed, as the service said it (`code: message`); `writeText` is what the person reads. */
  writeError: string | null = null;
  joinName = 'desk';
  joinRole: 'peer' | 'lead' = 'peer';
  error: string | null = null;
  /** The last start failed because another program listens on the service's port. */
  portTaken = false;
  playing = false;
  /** The event to scroll the feed to, once (a search result). */
  scrollTo: string | null = null;
  // Feedback stays in this window. It is never a message or a signal to an agent.
  readonly votes = new Map<string, 'up' | 'down'>();
  private membersAsked = 0;
  /** A send whose answer was lost keeps its request id, so sending the same again writes once. */
  private pending = new Map<string, { id: string; key: string }>();
  private launched: { room: string; harness: string; known: Set<string>; at: number; count: number; command: string[] } | null = null;
  private timer = 0;
  private player = 0;
  private debounce = 0;
  private polling = false;
  private again = false;
  private signature = '';
  private roomEpoch = 0;

  private readonly app: ChatApp;
  constructor(app: ChatApp) { super(); this.app = app; }

  // --- the view is shown or not -------------------------------------------------------------------

  show(): void {
    if (this.timer) return;
    void this.poll(true);
    this.timer = window.setInterval(() => void this.poll(), POLL_MS);
  }

  hide(): void {
    window.clearInterval(this.timer);
    this.timer = 0;
    this.stopPlay();
  }

  get running(): boolean { return this.status?.state === 'running'; }

  /** Why the last write failed, in words, without the service's code. */
  get writeText(): string | null { return this.writeError === null ? null : serviceError(this.writeError).text; }

  // --- reading ------------------------------------------------------------------------------------

  async poll(force = false): Promise<void> {
    if (this.polling) { this.again ||= force; return; }
    this.polling = true;
    try {
      this.status = await api.chatStatus();
      if (this.status.state === 'running') {
        const epoch = this.roomEpoch;
        this.rooms = await this.allRooms();
        if (epoch === this.roomEpoch && (!this.room || !this.rooms.some((room) => room.room_id === this.room))) {
          this.enter(this.rooms[0]?.room_id ?? null);
        }
        if (this.room) await this.loadRoom(this.room);
        this.forgetGone();
        this.watchLaunch();
      }
      this.error = null;
    } catch (error) {
      this.error = said(error);
    } finally {
      this.polling = false;
    }
    // A poll that changed nothing does not redraw: a click is never lost to a redraw under it.
    const signature = JSON.stringify([this.status, this.error, this.room,
      this.rooms.map((room) => [room.room_id, room.revision, room.closed_at, room.members]),
      this.members.map(m => [m.member_id, m.left_at, m.role, m.last_command_at, m.launch_state, this.unanswered.get(m.member_id)?.event_id]),
      this.events.length, this.events.at(-1)?.event_id]);
    if (force || signature !== this.signature) { this.signature = signature; this.changed(); }
    if (this.again) { this.again = false; void this.poll(true); }
  }

  private async allRooms(): Promise<Room[]> {
    const out: Room[] = [];
    let cursor: string | undefined;
    for (let page = 0; page < MAX_PAGES; page += 1) {
      const reply = await api.chatRooms(cursor);
      out.push(...reply.items);
      if (!reply.next_cursor) break;
      cursor = reply.next_cursor;
    }
    return out;
  }

  private async loadRoom(roomId: string): Promise<void> {
    const epoch = this.roomEpoch;
    const base = this.events;
    const asked = Date.now();
    const members = (await api.chatMembers(roomId)).items;
    if (epoch !== this.roomEpoch || roomId !== this.room) return;
    const since = base.length ? base[base.length - 1].timestamp : undefined;
    let cursor: string | undefined;
    const fresh: ChatEvent[] = [];
    for (let page = 0; page < MAX_PAGES; page += 1) {
      const reply = await api.chatLedger(roomId, { cursor, since });
      if (epoch !== this.roomEpoch || roomId !== this.room) return;
      fresh.push(...reply.items);
      if (!reply.next_cursor) break;
      cursor = reply.next_cursor;
    }
    this.members = members;
    this.membersAsked = asked;
    const merged = mergeEvents(base, fresh);
    // Polling can repeat the last timestamp. Ledger events are immutable.
    if (merged.length !== base.length) {
      this.events = merged;
      this.documents = undefined;
      if (this.textInput.trim()) this.searchEvents();
    }
    this.unanswered = unansweredMentions(this.current(), this.events, members, Date.now());
  }

  /** The window's member of the shown room, forgotten once it has left (or was retired). */
  private forgetGone(): void {
    const room = this.room;
    const mine = room ? this.mine[room] : undefined;
    if (!room || !mine || !this.members.length) return;
    const member = this.members.find((one) => one.member_id === mine.member_id);
    // Missing from a list asked for before the join is not gone: the list does not know it yet.
    const gone = member ? member.left_at !== null : this.membersAsked > (mine.at ?? 0);
    if (gone) { delete this.mine[room]; save('mukade.chat.members', this.mine); }
  }

  /** Poll for the new member and report if none appears within a minute. */
  private watchLaunch(): void {
    const launch = this.launched;
    if (!launch) return;
    const room = this.rooms.find((one) => one.room_id === launch.room);
    // A failed launch can join and leave between two polls, without changing the member count.
    const agent = this.members.find(m => m.room_id === launch.room && m.harness === launch.harness && !m.host && !launch.known.has(m.member_id));
    if (room && agent) {
      this.launched = null;
      if (canReceive(agent)) this.app.report(`${agent.name} joined ${room.name}`);
      else this.app.report(`${agent.name} · ${memberState(agent)}. Check the launch terminal.`, true);
    } else if (room && room.room_id !== this.room && room.members > launch.count) {
      this.launched = null;
      this.app.report(`A member joined ${room.name}`);
    } else if (Date.now() - launch.at > 60_000) {
      this.launched = null;
      this.app.report(`No new ${launch.harness} member appeared in ${room?.name ?? 'the room'} within a minute. Check the terminal running ${commandLine(launch.command)}`, true);
    }
  }

  current(): Room | undefined {
    return this.rooms.find((room) => room.room_id === this.room);
  }

  private enter(id: string | null): void {
    if (id === this.room) return;
    this.roomEpoch += 1;
    this.room = id;
    this.resetText();
    this.events = [];
    this.members = [];
    this.unanswered.clear();
    this.openMember = null;
    this.writeError = null;
    this.stopPlay();
  }

  pickRoom(id: string): void {
    if (id === this.room) return;
    this.enter(id);
    this.changed();
    void this.poll(true);
  }

  /** Show a room, with a member's details open or an event selected (search, a session's rooms). */
  openRoom(roomId: string, at: { member?: string; event?: string } = {}): void {
    this.enter(roomId);
    if (at.member) { this.view = 'feed'; this.openMember = at.member; this.membersOpen = true; }
    if (at.event) {
      this.picked.set(roomId, at.event);
      this.resetText();
      this.kinds = [...GROUPS];
      this.only = [];
      this.view = 'feed';
      this.scrollTo = at.event;
    }
    this.app.switchView('chat');
    this.changed();
    void this.poll(true);
  }

  // --- the selection and the filter ---------------------------------------------------------------

  filter(): Filter {
    return { kinds: this.kinds, members: this.only, events: this.hits };
  }

  shown(): ChatEvent[] {
    const filter = this.filter();
    return this.events.filter((event) => passes(event, filter, this.members));
  }

  selected(): ChatEvent | undefined {
    const id = this.room ? this.picked.get(this.room) : undefined;
    const filter = this.filter();
    const picked = id === undefined ? undefined : this.events.find(event => event.event_id === id);
    if (picked && passes(picked, filter, this.members)) return picked;
    for (let i = this.events.length - 1; i >= 0; i--) {
      if (passes(this.events[i], filter, this.members)) return this.events[i];
    }
    return undefined;
  }

  select(id: string): void {
    const event = this.events.find((one) => one.event_id === id);
    if (!this.room || !event) return;
    if (event === this.events.at(-1)) this.picked.delete(this.room); else this.picked.set(this.room, id);
    // An event the filter hides clears the filter, so the selection is always in sight.
    if (!passes(event, this.filter(), this.members)) this.clearFilter();
    this.changed();
  }

  /** The person picked an event (the replay's slider, a member's instruction): the replay stops. */
  choose(id: string): void {
    this.stopPlay();
    this.select(id);
  }

  /** The next or previous event the filter shows; false at either end. */
  step(by: number): boolean {
    const shown = this.shown();
    const current = this.selected();
    const at = current ? shown.indexOf(current) : -1;
    const next = shown[at < 0 ? (by > 0 ? 0 : shown.length - 1) : at + by];
    if (!next) return false;
    this.select(next.event_id);
    return true;
  }

  toggleKind(group: Group): void {
    const kinds = this.kinds.includes(group) ? this.kinds.filter((one) => one !== group) : [...this.kinds, group];
    if (!kinds.length) return;
    this.kinds = GROUPS.filter((one) => kinds.includes(one));
    this.changed();
  }

  toggleOnly(id: string): void {
    this.only = this.only.includes(id) ? this.only.filter((one) => one !== id) : [...this.only, id];
    this.changed();
  }

  private resetText(): void {
    window.clearTimeout(this.debounce);
    this.textInput = '';
    this.searching = false;
    this.documents = undefined;
    this.hits = undefined;
    this.search.clear();
  }

  private searchEvents(): void {
    const query = this.textInput.trim();
    const events = this.events;
    this.documents ??= events.map(eventDocument);
    this.search.search(this.documents, query, ({ hits, mode }) => {
      if (query !== this.textInput.trim() || events !== this.events) return;
      this.searching = mode === 'loading';
      this.hits = new Set(hits.map(i => events[i].event_id));
      this.changed();
    });
  }

  setText(value: string): void {
    window.clearTimeout(this.debounce);
    this.textInput = value;
    if (!value.trim()) this.resetText();
    else {
      this.searching = true;
      this.debounce = window.setTimeout(() => this.searchEvents(), 100);
    }
    this.changed();
  }

  clearFilter(): void {
    this.kinds = [...GROUPS];
    this.only = [];
    this.resetText();
    this.changed();
  }

  get filtered(): boolean { return this.textInput.trim() !== '' || this.kinds.length < GROUPS.length || this.only.length > 0; }

  setView(view: ChatViewId): void {
    if (this.view === view) return;
    this.view = view;
    save('mukade.chat.view', view);
    if (view !== 'graph') this.stopPlay();
    if (view === 'swarm') {
      this.membersOpen = false;
      if (this.filtered) this.clearFilter();
    }
    this.changed();
  }

  replay(id: string): void {
    this.choose(id);
    this.setView('graph');
  }

  stepReplay(by: number): void {
    this.stopPlay();
    this.setView('graph');
    if (!this.step(by)) this.changed();
  }

  showMessage(id: string): void {
    this.choose(id);
    this.scrollTo = id;
    this.setView('feed');
    this.changed();
  }

  rate(event: ChatEvent, vote: 'up' | 'down' | null): void {
    const key = event.room_id + '/' + event.event_id;
    if (vote) this.votes.set(key, vote); else this.votes.delete(key);
    this.app.report(vote ? 'Feedback kept in this window only' : 'Feedback removed');
    this.changed();
  }

  /** Play the room back from the selection, one event a second; from the start at the newest. */
  togglePlay(): void {
    if (this.playing) { this.stopPlay(); this.changed(); return; }
    this.setView('graph');
    const shown = this.shown();
    if (!shown.length) return;
    if (this.selected() === shown.at(-1)) this.select(shown[0].event_id);
    this.playing = true;
    this.player = window.setInterval(() => { if (!this.step(1)) { this.stopPlay(); this.changed(); } }, PLAY_MS);
    this.changed();
  }

  private stopPlay(): void {
    window.clearInterval(this.player);
    this.player = 0;
    this.playing = false;
  }

  /** A room is open: the commands of a room (launch, play) are available. */
  get hasRoom(): boolean { return Boolean(this.current()); }

  setMembersOpen(open: boolean | null): void {
    this.membersOpen = open;
    this.changed();
  }

  toggleMember(id: string): void {
    this.openMember = this.openMember === id ? null : id;
    // Docked, the members are open already; as a drawer a member asks for them.
    if (this.openMember !== null) this.membersOpen = true;
    this.changed();
  }

  // --- the composer -------------------------------------------------------------------------------

  draft(): Draft {
    const room = this.room ?? '';
    this.drafts[room] ??= { text: '', to: [] };
    return this.drafts[room];
  }

  private saveDrafts(): void {
    // An empty draft is not kept.
    for (const [room, draft] of Object.entries(this.drafts)) if (!draft.text && !draft.to.length) delete this.drafts[room];
    save('mukade.chat.drafts', this.drafts);
  }

  setDraft(text: string): void {
    if (!this.room) return;
    this.draft().text = text;
    this.saveDrafts();
    if (this.writeError) this.writeError = null;
    this.changed();
  }

  /** Who a message is for: nobody picked is everyone. */
  setRecipients(to: string[]): void {
    this.draft().to = to;
    this.writeError = null;
    this.saveDrafts();
    this.changed();
  }

  /** Puts `@name` at the end of the draft. */
  mention(member: Member): void {
    const text = this.draft().text;
    this.setDraft(`${text}${text && !/\s$/.test(text) ? ' ' : ''}@${member.name} `);
  }

  setJoin(name: string, role: 'peer' | 'lead' = this.joinRole): void {
    this.joinName = name.trim();
    this.joinRole = role;
    this.writeError = null;
    this.changed();
  }

  // --- writing ------------------------------------------------------------------------------------

  /** One write with a fresh request id; null when it failed (`writeError` says why). */
  private async write<T>(what: string, operation: string, args: Record<string, unknown>): Promise<T | null> {
    this.busy = what;
    this.writeError = null;
    this.changed();
    try {
      return await api.chatWrite<T>(operation, { request_id: requestId(), ...args });
    } catch (error) {
      this.writeError = errorText(error);
      return null;
    } finally {
      this.busy = null;
    }
  }

  /** A room's administration: a failure goes to the status row, not to the composer. */
  private async administer(what: string, operation: string, room: Room, args: Record<string, unknown> = {}, undo?: () => Promise<void>): Promise<boolean> {
    const done = await this.write(what, operation, { room_id: room.room_id, ...args });
    if (done === null) { this.app.report(`${what} ${room.name} failed: ${this.writeText}`, true); this.writeError = null; }
    else this.app.report(`${operation === 'close' ? 'Closed' : operation === 'reopen' ? 'Reopened' : 'Deleted'} ${room.name}`, false, undo);
    await this.poll(true);
    return done !== null;
  }

  setRole(target: Member, role: string): Promise<void> {
    return this.manageMember(target, role);
  }

  confirmRetire(target: Member): void {
    const room = this.current();
    if (!room || !canManage(room, this.members, this.mine[room.room_id]?.member_id, target)) return;
    this.app.confirm(`Retire ${target.name} from ${room.name}?`,
      'This revokes the agent’s room access and keeps its messages. Mukade won’t close its terminal.',
      'Retire member', () => this.manageMember(target, null));
  }

  /** Recheck the host and the target after confirmation. A null role retires the member. */
  private async manageMember(target: Member, role: string | null): Promise<void> {
    const room = this.current();
    const mine = room && this.mine[room.room_id];
    const current = this.members.find(m => m.member_id === target.member_id);
    if (this.busy || !room || !mine || !current || current.role !== target.role || !canManage(room, this.members, mine.member_id, current) ||
        (role !== null && (!canReceive(current) || current.role === role || !ROLES.some(([allowed]) => allowed === role)))) {
      this.app.report('The room or member changed. Review permissions again.', true);
      return;
    }
    const args = { room_id: room.room_id, member_handle: mine.handle, member_id: current.member_id };
    const result = role === null ? await this.write('retiring member', 'retire', args)
      : await this.write('changing role', 'set_role', { ...args, role });
    if (result === null) {
      this.app.report((role === null ? 'Could not retire member: ' : 'Role change failed: ') + this.writeText, true);
      this.writeError = null;
    } else this.app.report(role === null ? `Retired ${current.name} from ${room.name}` : current.name + ' is now ' + role);
    await this.poll(true);
  }

  async join(room: Room): Promise<boolean> {
    if (this.busy) return false;
    const refusal = memberNameRefusal(this.joinName, this.members);
    if (refusal) { this.writeError = refusal; this.changed(); return false; }
    const joined = await this.write<Joined>('joining', 'join', { room_id: room.room_id, harness: 'desktop', role: this.joinRole, name: this.joinName, host: true });
    if (joined) {
      this.mine[room.room_id] = { member_id: joined.member_id, handle: joined.member_handle, name: joined.name ?? this.joinName, role: joined.role ?? this.joinRole, at: Date.now() };
      save('mukade.chat.members', this.mine);
      // The composer in place of the form says it: the status row keeps it, and no notice covers the composer.
      this.app.summary(`The window joined ${room.name} as ${this.joinName}`);
    }
    await this.poll(true);
    return joined !== null;
  }

  async rejoin(room: Room): Promise<void> {
    const mine = this.mine[room.room_id];
    if (!mine || this.busy) return;
    const joined = await this.write<Joined>('rejoining', 'rejoin', { room_id: room.room_id, member_id: mine.member_id, host: true });
    if (joined) {
      this.mine[room.room_id] = { ...mine, handle: joined.member_handle, at: Date.now() };
      save('mukade.chat.members', this.mine);
      this.app.summary(`The window rejoined ${room.name} as ${mine.name}, with a new handle`);
    }
    await this.poll(true);
  }

  async leave(room: Room): Promise<void> {
    const mine = this.mine[room.room_id];
    if (!mine || this.busy) return;
    const left = await this.write('leaving', 'leave', { room_id: room.room_id, member_handle: mine.handle });
    // A handle the service no longer knows has nothing left to leave.
    if (left !== null || this.writeError?.startsWith('stale_member')) {
      delete this.mine[room.room_id];
      save('mukade.chat.members', this.mine);
      this.writeError = null;
      this.app.summary(`The window left ${room.name}`);
    }
    await this.poll(true);
  }

  /** Sends `text` as the window's member. A refusal or a failure keeps the draft, so nothing typed is lost. */
  async send(text: string): Promise<void> {
    const room = this.current();
    const mine = room ? this.mine[room.room_id] : undefined;
    if (!room || !mine || this.busy) return;
    const refusal = sendRefusal(text) ?? recipientRefusal(text, this.draft().to, this.members);
    if (refusal) { this.writeError = refusal; this.draft().text = text; this.saveDrafts(); this.changed(); return; }
    const draft = this.draft();
    const key = JSON.stringify([text, draft.to]);
    const lost = this.pending.get(room.room_id);
    const id = lost?.key === key ? lost.id : requestId();
    this.pending.set(room.room_id, { id, key });
    this.busy = 'sending';
    this.writeError = null;
    this.changed();
    try {
      await api.chatWrite('send', { request_id: id, room_id: room.room_id, member_handle: mine.handle, text, ...(draft.to.length ? { recipients: draft.to } : {}) });
      this.pending.delete(room.room_id);
      draft.text = '';
      this.saveDrafts();
      this.picked.delete(room.room_id);
    } catch (error) {
      // A lost answer keeps the request id: sending the same again cannot write twice. A refusal does not.
      if (errorKind(error) !== 'unreachable') this.pending.delete(room.room_id);
      this.writeError = errorText(error);
      draft.text = text;
      this.saveDrafts();
    } finally {
      this.busy = null;
    }
    await this.poll(true);
  }

  // --- rooms --------------------------------------------------------------------------------------

  /** Opens a room by name; the dialog has checked the name. The answer is the room's id, or null with the failure reported to `onError` (or `writeError` when omitted). */
  async openNewRoom(name: string, onError?: (message: string) => void): Promise<string | null> {
    if (roomNameRefusal(name) || roomNamed(this.rooms, name)) return null;
    try {
      const opened = await api.chatWrite<{ room_id?: string }>('open', { request_id: requestId(), name });
      this.app.report(`Opened ${name}`);
      if (opened.room_id) {
        this.enter(opened.room_id);
        this.changed();
      }
      await this.poll(true);
      const id = opened.room_id ?? roomNamed(this.rooms, name)?.room_id ?? null;
      if (id && id !== this.room) this.pickRoom(id);
      return id;
    } catch (error) {
      if (onError) onError(said(error));
      else this.writeError = errorText(error);
      return null;
    }
  }

  /** A room closes at once, and the notice has Undo: it opens the room again. */
  async closeRoom(room: Room): Promise<void> {
    await this.administer('Closing', 'close', room, {}, () => this.reopen(room));
  }

  async reopen(room: Room): Promise<void> {
    await this.administer('Reopening', 'reopen', room);
  }

  /** Delete asks with the room's summary from the service, and deletes that revision only. */
  async deleteRoom(room: Room): Promise<void> {
    let fresh: Room | undefined;
    try { fresh = (await this.allRooms()).find((one) => one.room_id === room.room_id); } catch (error) { this.app.report(said(error), true); return; }
    if (!fresh) { await this.poll(true); return; }
    const summary = `${fresh.members} member${fresh.members === 1 ? '' : 's'} and ${fresh.events} event${fresh.events === 1 ? '' : 's'} go with it, for good (revision ${fresh.revision}).`;
    const target = fresh;
    this.app.confirm(`Delete ${target.name}?`, summary, `Delete ${target.name}`, () => void this.administer('Deleting', 'delete', target, { expected_revision: target.revision, confirm: true }));
  }

  // --- the service and launches -------------------------------------------------------------------

  /** Starts the service; `newPort`: on a free port, when another program took the one it used. */
  async startService(newPort = false): Promise<void> {
    if (this.busy) return;
    this.busy = 'starting the service';
    this.changed();
    try {
      await api.chatStart(newPort ? 0 : undefined);
      this.portTaken = false;
      this.app.report(newPort ? 'Chat service started on a new port' : 'Chat service started');
    } catch (error) {
      const failure = serviceError(errorText(error));
      this.portTaken = failure.code === 'port_unavailable';
      this.app.report(this.portTaken ? 'The chat service did not start: another program uses its port' : `The chat service did not start: ${failure.text}`, true);
    } finally {
      this.busy = null;
    }
    await this.poll(true);
  }

  /** Stopping the service cuts what the members are doing in it: it asks first. */
  stopService(): void {
    const open = this.rooms.filter((room) => room.closed_at === null);
    const members = open.reduce((sum, room) => sum + room.members, 0);
    const text = `${members} member${members === 1 ? '' : 's'} in ${open.length} open room${open.length === 1 ? '' : 's'} stop receiving until it starts again. Rooms and messages stay.`;
    this.app.confirm('Stop the chat service?', text, 'Stop the service', () => void this.stop());
  }

  private async stop(): Promise<void> {
    this.busy = 'stopping the service';
    this.changed();
    try {
      await api.chatStop();
      this.app.report('Chat service stopped');
    } catch (error) {
      this.app.report(`The chat service did not stop: ${said(error)}`, true);
    } finally {
      this.busy = null;
    }
    await this.poll(true);
  }

  /** Runs an agent in the shown room, in a new terminal; answers the command it runs. */
  async launch(harness: string, role: string, listen: number, cwd?: string, waitForMention = false): Promise<string[]> {
    const room = this.current();
    if (!room) throw new Error('Pick a room first');
    const known = new Set(this.members.map(m => m.member_id));
    const command = await api.chatLaunch(harness, room.name, role, listen, cwd, waitForMention);
    this.launched = { room: room.room_id, harness, known, at: Date.now(), count: room.members, command };
    const name = HARNESSES.find(([key]) => key === harness)?.[1] ?? harness;
    this.app.report(`Launching ${name} in ${room.name}. ${waitForMention ? 'Mention the agent to start its first turn.' : 'The first turn starts immediately.'}`);
    return command;
  }
}
