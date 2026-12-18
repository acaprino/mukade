import { eventLine } from '../chatmodel.ts';
import type { ChatEvent, EntryView, Room, SessionRow } from '../types.ts';
import { SearchIndex, type Document } from './rank.ts';
import type { Answer, Request } from './worker.ts';

// A room name is often a slug. "hop-review" should also match the concept of review alone.
export const roomDocument = (room: Pick<Room, 'name' | 'room_id'>): Document => ({
  text: room.name, extra: room.room_id, labels: room.name.split(/[-_.]+/).filter(part => part && part !== room.name),
});
export const sessionDocument = (row: SessionRow): Document => ({ text: row.title ?? '', extra: row.id + '\n' + (row.cwd ?? '') });
export const eventDocument = (event: ChatEvent): Document => ({
  text: eventLine(event, new Map()).text,
  extra: [event.event_id, event.kind, event.actor.type === 'member' ? event.actor.name : 'local admin'].join('\n'),
});
export const entryDocument = (entry: EntryView): Document => ({
  text: entry.blocks.map(block => block.text).join('\n'),
  extra: [entry.id, ...entry.blocks.map(block => block.name ?? block.role)].join('\n'),
});

let next = 0;
let worker: Worker | null | undefined;
let idle: ReturnType<typeof setTimeout> | undefined;
const active = new Map<number, (answer?: Answer) => void>();

function sharedWorker() {
  if (worker === undefined) {
    try {
      worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data }: MessageEvent<Answer>) => active.get(data.id)?.(data);
      worker.onerror = () => {
        worker?.terminate();
        worker = null;
        for (const deliver of active.values()) deliver();
        active.clear();
      };
    } catch { worker = null; }
  }
  return worker;
}

// One index per open search. Only send the corpus when it changes. A newer query
// supersedes both the immediate lexical reply and the later multilingual reply.
export class SearchScope {
  private id = ++next;
  private ticket = 0;
  private previous?: readonly Document[];

  search(documents: readonly Document[], query: string, receive: (result: Answer) => void) {
    const id = this.id;
    const ticket = ++this.ticket;
    const deliver = (answer?: Answer) => {
      if (answer && answer.ticket !== ticket) return;
      receive(answer ?? { id, ticket, hits: new SearchIndex(documents).rank(query), mode: 'lexical' });
    };
    clearTimeout(idle);
    const target = sharedWorker();
    if (!target) { deliver(); return; }
    active.set(id, deliver);
    target.postMessage({ id, ticket, query, documents: documents === this.previous ? undefined : documents } satisfies Request);
    this.previous = documents;
  }

  clear() {
    if (active.delete(this.id)) worker?.postMessage({ id: this.id, ticket: ++this.ticket, query: '' } satisfies Request);
    this.previous = undefined;
    // Keep rapid reopenings warm, then release the model and vocabulary as well.
    if (worker && !active.size) {
      clearTimeout(idle);
      idle = setTimeout(() => {
        worker?.terminate();
        worker = undefined;
      }, 120_000);
    }
  }
}
