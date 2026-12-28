// Merge a completed test.ps1 -Connector run without reading profiles, chat logs or credentials.
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
const {
  values: { lab, run, out, suites },
} = parseArgs({
  options: {
    lab: { type: 'string' },
    run: { type: 'string' },
    out: { type: 'string' },
    suites: { type: 'string', default: 'http,harness,start' },
  },
});
const files = {
  http: 'connector',
  harness: 'connector-harness',
  start: 'launch',
  qwen: 'inference',
  smol: 'inference',
};
if (!lab || !out || !run || !/^[a-zA-Z0-9_-]+$/.test(run))
  throw Error('Use --lab DIR --run NAME --out FRESH_DIR [--suites http,harness,start,qwen,smol]');
const report = { run, rows: [], summary: [] };
for (const suite of new Set(suites.split(','))) {
  if (!Object.hasOwn(files, suite)) throw Error('Unknown suite');
  const file = path.join(lab, 'runs', 'conn-' + run + '-' + suite, files[suite] + '.json');
  const doc = JSON.parse(fs.readFileSync(file, 'utf8'));
  if (!doc.ended || !doc.rows?.length) throw Error('Incomplete file ' + file);
  if (['smol', 'qwen'].includes(suite) && doc.model !== 'lab-' + suite) throw Error('Unexpected local model');
  const s = {
    suite,
    passed: 0,
    failed: 0,
    limits: 0,
    qualityMisses: 0,
    started: doc.started,
    ended: doc.ended,
    model: doc.model,
    sha256: doc.sha256,
    sidecarSha256: doc.sidecarSha256,
    bursts: doc.bursts,
    catalog: doc.catalog,
  };
  for (const r of doc.rows) {
    const status = r.ok ? 'passed' : r.limitation ? 'limits' : 'failed';
    s[status]++;
    if (r.exactLime === false) s.qualityMisses++;
    report.rows.push({ suite, status, ...r });
  }
  report.summary.push(s);
}
const columns = [
  'suite',
  'group',
  'id',
  'size',
  'name',
  'round',
  'label',
  'status',
  'ms',
  'exitMs',
  'closeMs',
  'exit',
  'kind',
  'hits',
  'bytes',
  'serverMs',
  'exactLime',
  'beforeRequestMs',
  'readback',
  'leak',
];
const quote = (x) => '"' + String(x ?? '').replaceAll('"', '""') + '"';
fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
fs.mkdirSync(out);
fs.writeFileSync(path.join(out, 'summary.json'), JSON.stringify(report, null, 2));
fs.writeFileSync(
  path.join(out, 'checks.csv'),
  [columns, ...report.rows.map((r) => columns.map((c) => (c === 'serverMs' ? r.wire?.serverMs : r[c])))]
    .map((row) => row.map(quote).join(','))
    .join('\r\n') + '\r\n',
);
console.log(JSON.stringify(report.summary, null, 2));
if (report.summary.some((s) => s.failed)) process.exitCode = 1;
