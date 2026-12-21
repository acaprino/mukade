// Static Model2Vec inference for minishlab/potion-multilingual-128M.
export const DIM = 256;

export class Potion {
  private ids = new Map<string, number>();
  private longest = new Uint16Array(65536);
  private scores: Float32Array;
  private scale: Float32Array;
  private values: Int8Array;

  constructor(bytes: ArrayBuffer) {
    const header = new DataView(bytes);
    if (header.getUint32(0) !== 0x4d4b3031) throw Error('Unsupported search model');
    const count = header.getUint32(4, true);
    this.scores = new Float32Array(bytes, 8, count);
    this.scale = new Float32Array(bytes, 8 + count * 4, count);
    this.values = new Int8Array(bytes, 8 + count * 8, count * DIM);
    const vocab = new TextDecoder().decode(new Uint8Array(bytes, 8 + count * (8 + DIM))).split('\n');
    if (vocab.length !== count) throw Error('Incomplete search model');
    vocab.forEach((word, i) => {
      this.ids.set(word, i);
      const first = word.charCodeAt(0);
      this.longest[first] = Math.max(this.longest[first], word.length);
    });
  }

  // Unigram segmentation with the tokenizer's metaspace prefix. No piece spans two
  // words. Backtrack the highest scoring sequence, skipping unknown code points.
  private pieces(word: string, ids: number[]) {
    const input = '▁' + word;
    const known = this.ids.get(input);
    if (known !== undefined) { ids.push(known); return; }
    const n = input.length;
    const best = new Float64Array(n + 1).fill(-Infinity);
    const last = new Int32Array(n + 1);
    const prev = new Int32Array(n + 1);
    best[0] = 0;
    for (let i = 0; i < n; i++) {
      if (!Number.isFinite(best[i])) continue;
      const next = i + (input.codePointAt(i)! > 0xffff ? 2 : 1);
      const end = Math.min(n, i + this.longest[input.charCodeAt(i)]);
      if (best[i] - 31 > best[next]) {
        best[next] = best[i] - 31;
        prev[next] = i;
        last[next] = -1;
      }
      for (let j = next; j <= end; j++) {
        const id = this.ids.get(input.slice(i, j));
        if (id === undefined) continue;
        const score = best[i] + this.scores[id];
        if (score > best[j]) {
          best[j] = score;
          prev[j] = i;
          last[j] = id;
        }
      }
    }
    for (let pos = n; pos > 0; pos = prev[pos]) if (last[pos] >= 0) ids.push(last[pos]);
  }

  encode(words: string[]): Float32Array | undefined {
    const ids: number[] = [];
    for (const word of words) {
      // Keep CJK phrases even without whitespace. Bound work for long identifiers.
      for (let i = 0; i < word.length; i += 128) this.pieces(word.slice(i, i + 128), ids);
    }
    if (!ids.length) return;
    const out = new Float32Array(DIM);
    for (const id of ids) {
      const weight = this.scale[id];
      for (let j = 0; j < DIM; j++) out[j] += weight * this.values[id * DIM + j];
    }
    let norm = 0;
    for (const v of out) norm += v * v;
    if (!norm) return;
    const factor = 1 / Math.sqrt(norm);
    for (let j = 0; j < DIM; j++) out[j] *= factor;
    return out;
  }
}
