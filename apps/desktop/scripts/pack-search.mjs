// Produce local static embeddings for Vite and Tauri. No Python or inference runtime.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const revision = '73908c3438cf03b6a01bcb9611d62b23d0726f08';
const source = 'https://huggingface.co/minishlab/potion-multilingual-128M/resolve/' + revision;
const output = fileURLToPath(new URL('../public/search/', import.meta.url));
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const digest = 'f09929c5ee8dcf0881e41193cdc779f02b436653da5105f01d3fd03cd1872e41';
const asset = join(output, 'potion-128m.bin');
if (existsSync(asset) && sha(readFileSync(asset)) === digest) process.exit(0);

const local = process.argv[2];
const dir = local ?? mkdtempSync(join(tmpdir(), 'mukade-'));
function read(name, hash) {
  const file = join(dir, name);
  if (!local) execFileSync('curl', ['-fsSL', '--retry', '3', '--max-time', '600',
    '-o', file, source + '/' + name], { stdio: 'inherit' });
  const bytes = readFileSync(file);
  if (sha(bytes) !== hash) throw Error('Wrong SHA-256 for ' + name);
  return bytes;
}

try {
  console.log('Preparing multilingual search from ' + (local ?? source));
  const tokenizer = read('tokenizer.json', '19f1909063da3cfe3bd83a782381f040dccea475f4816de11116444a73e1b6a1');
  const { vocab } = JSON.parse(tokenizer).model;
  const tensor = read('model.safetensors', '14b5eb39cb4ce5666da8ad1f3dc6be4346e9b2d601c073302fa0a31bf7943397');
  const offset = Number(tensor.readBigUInt64LE()) + 8;
  const [count, dim] = JSON.parse(tensor.subarray(8, offset)).embeddings.shape;
  const values = new Float32Array(tensor.buffer, tensor.byteOffset + offset, count * dim);
  // MK01 | token count | unigram log probabilities | row scales | signed weights | UTF-8 vocabulary.
  const table = Buffer.alloc(8 + count * (8 + dim));
  table.write('MK01');
  table.writeUInt32LE(count, 4);
  for (let i = 0; i < count; i++) {
    table.writeFloatLE(vocab[i][1], 8 + i * 4);
    let peak = 0;
    for (let j = 0; j < dim; j++) peak = Math.max(peak, Math.abs(values[i * dim + j]));
    const scale = peak / 127 || 1;
    table.writeFloatLE(scale, 8 + (count + i) * 4);
    for (let j = 0; j < dim; j++) table[8 + count * 8 + i * dim + j] = Math.round(values[i * dim + j] / scale);
  }
  const bytes = Buffer.concat([table, Buffer.from(vocab.map(v => v[0]).join('\n'))]);
  if (sha(bytes) !== digest) throw Error('Unexpected search data');
  console.log('Prepared ' + bytes.length + ' bytes');
  mkdirSync(output, { recursive: true });
  writeFileSync(asset, bytes);
} finally {
  if (!local) rmSync(dir, { recursive: true, force: true });
}
