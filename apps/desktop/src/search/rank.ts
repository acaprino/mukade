import { DIM, type Potion } from './potion.ts';

// Local hybrid retrieval. Exact strings and identifiers win, BM25 ranks word matches,
// and normalized Model2Vec vectors can add related results without shared words.
export type Document = { text: string; extra?: string; heading?: string; labels?: string[] };
const fold = (s: string) => s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().trim();
const terms = (s: string) => s.match(/[\p{L}\p{N}]+/gu) ?? [];
const wordsForModel = (s: string) => s.normalize('NFKC').toLowerCase().match(/[\p{L}\p{M}]+/gu) ?? [];
const stop = new Set('a an and are as at be by can do does for from how i in is it my of on or that the this to was what where which with you'.split(' '));

function similarity(a?: Float32Array, b?: Float32Array): number {
  if (!a || !b) return 0;
  let dot = 0;
  for (let i = 0; i < DIM; i++) dot += a[i] * b[i];
  return dot;
}

interface Row {
  plain: string; title: string; length: number; frequencies: Map<string, number>; vectors: Float32Array[];
}

export class SearchIndex {
  private rows: Row[];
  private frequency = new Map<string, number>();
  private average: number;
  private model?: Pick<Potion, 'encode'>;

  constructor(documents: readonly Document[], model?: Pick<Potion, 'encode'>) {
    this.model = model;
    let size = 0;
    this.rows = documents.map(({ text, extra, heading, labels }) => {
      const title = fold(heading ?? text);
      const content = heading ? title + '\n' + fold(text) : title;
      const plain = extra ? content + '\n' + fold(extra) : content;
      // Preserve exact search over the full field. Bound tokenization on large tool outputs.
      const words = terms(content.slice(0, 8192));
      const lexical = extra ? [...words, ...terms(fold(extra).slice(0, 1024))] : words;
      const frequencies = new Map<string, number>();
      for (const word of lexical) frequencies.set(word, (frequencies.get(word) ?? 0) + 1);
      for (const word of frequencies.keys()) this.frequency.set(word, (this.frequency.get(word) ?? 0) + 1);
      size += lexical.length;
      // Short passages retain a specific topic in a long turn. IDs and paths stay lexical.
      const vectors: Float32Array[] = [];
      if (model) for (const label of [heading, ...(labels ?? [])]) {
        if (!label) continue;
        const subject = model.encode(wordsForModel(label));
        if (subject) vectors.push(subject);
      }
      const semantic = model ? wordsForModel(text.slice(0, 4096)) : [];
      if (model) for (let i = 0; i < Math.min(semantic.length, 384); i += 48) {
        const vector = model.encode(semantic.slice(i, i + 48));
        if (vector) vectors.push(vector);
      }
      return { plain, title, length: lexical.length, frequencies, vectors };
    });
    this.average = size / documents.length || 1;
  }

  rank(input: string): number[] {
    const query = fold(input);
    const quoted = query.length >= 2 && query.startsWith('"') && query.endsWith('"');
    const phrase = quoted ? query.slice(1, -1).trim() : query;
    if (!phrase) return [];
    const exact = quoted || (phrase.length < 3 && /^[\x00-\x7F]+$/.test(phrase)) || /^--|[\\/:]|[0-9a-f]{8}[-0-9a-f]*$/.test(phrase);
    const tokens = exact ? [] : terms(phrase.slice(0, 512)).filter(w => !stop.has(w));
    const weights = new Map<string, number>();
    for (const w of tokens) {
      const df = this.frequency.get(w) ?? 0;
      weights.set(w, Math.log(1 + (this.rows.length - df + 0.5) / (df + 0.5)));
    }
    // Technical nouns often differ only at the end across languages. For an
    // unknown long word allow one different final letter, never in IDs or quotes.
    const endings: string[] = [];
    if (!exact && /^\p{L}{8,}$/u.test(phrase) && !this.frequency.has(phrase)) {
      const stem = phrase.slice(0, -1);
      for (const word of this.frequency.keys()) {
        if (word.length <= phrase.length && word.startsWith(stem)) endings.push(word);
      }
    }
    const vector = !exact && !/[_\d]/.test(phrase) ? this.model?.encode(wordsForModel(input.slice(0, 512))) : undefined;
    const hits: { index: number; score: number; semantic: boolean; cosine: number }[] = [];
    let best = 0;
    this.rows.forEach((row, index) => {
      const literal = row.plain.includes(phrase);
      if (!literal && (exact || !weights.size && !vector)) return;
      let bm25 = 0, matched = 0;
      for (const [word, idf] of weights) {
        const tf = row.frequencies.get(word);
        if (!tf) continue;
        matched++;
        bm25 += idf * tf * 2.2 / (tf + 1.2 * (0.25 + 0.75 * row.length / this.average));
      }
      let cosine = 0;
      if (vector) for (const part of row.vectors) cosine = Math.max(cosine, similarity(vector, part));
      const coverage = matched / weights.size || 0;
      const variant = !literal && endings.some(word => row.frequencies.has(word));
      const semantic = !literal && !variant && coverage < 0.6;
      if (semantic && cosine < 0.25) return;
      best = Math.max(best, cosine);
      const priority = row.title === phrase ? 12 : literal ? (row.title.includes(phrase) ? 8 : 7) : coverage === 1 ? 3 : variant ? 1 : 0;
      const score = priority + 2 * bm25 / (bm25 + 3) + coverage + 2 * cosine;
      hits.push({ index, score, semantic, cosine });
    });
    // Do not fill a tree or a conversation with weakly related rows.
    let related = 0;
    return hits.sort((a, b) => b.score - a.score)
      .filter(hit => !hit.semantic || (hit.cosine >= best * 0.72 && related++ < 12))
      .map(hit => hit.index);
  }
}
