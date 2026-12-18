import { Potion } from './potion.ts';
import { SearchIndex, type Document } from './rank.ts';

export type Request = { id: number; ticket: number; query: string; documents?: readonly Document[] };
export type Answer = { id: number; ticket: number; hits: number[]; mode: 'loading' | 'hybrid' | 'lexical' };
type Dataset = { documents: readonly Document[]; index: SearchIndex; latest: Request };

const datasets = new Map<number, Dataset>();
let model: Potion | undefined;
let mode: Answer['mode'] = 'loading';
let started = false;

function answer({ index, latest: { id, ticket, query } }: Dataset) {
  self.postMessage({ id, ticket, hits: index.rank(query), mode } satisfies Answer);
}

async function start() {
  started = true;
  try {
    const response = await fetch('/search/potion-128m.bin');
    if (!response.ok) throw Error('Search model unavailable');
    model = new Potion(await response.arrayBuffer());
    mode = 'hybrid';
  } catch {
    mode = 'lexical';
  }
  for (const data of datasets.values()) {
    if (model) data.index = new SearchIndex(data.documents, model);
    answer(data);
  }
}

self.onmessage = ({ data }: MessageEvent<Request>) => {
  const { id, documents, query } = data;
  if (!query) { datasets.delete(id); return; }
  if (documents) datasets.set(id, { documents, index: new SearchIndex(documents, model), latest: data });
  const dataset = datasets.get(id);
  if (!dataset) return;
  dataset.latest = data;
  answer(dataset);
  if (!started) void start();
};
