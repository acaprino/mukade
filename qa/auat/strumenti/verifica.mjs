// Optional local check. The native runner remains AUAT. No Windows services or accounts here.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { AstBuilder, GherkinClassicTokenMatcher, Parser, compile } from '@cucumber/gherkin';
import { IdGenerator } from '@cucumber/messages';
import { sampleRecords } from '../setup.mjs';
import steps from '../steps.mjs';
import preview from './passi-anteprima.mjs';
import { lab, vagoSteps } from './vago.mjs';

const root = new URL('../', import.meta.url);
const newId = IdGenerator.incrementing();
const ids = new Set();
const commands = new Map();
const jobs = [];
const args = process.argv.slice(2);
const vago = args.includes('--vago');
const browserOnly = args.includes('--browser');
const requested = args.filter(arg => !['--browser', '--vago'].includes(arg));
if (vago && browserOnly) throw Error('Scegli una modalità di esecuzione');
if (requested.length && !browserOnly && !vago) throw Error('Per selezionare i casi usa --browser o --vago');
class Stop extends Error {}
async function until(code, test, { timeout = 7000 } = {}) {
  const end = Date.now() + timeout;
  do {
    const value = await test();
    if (value) return value;
    await new Promise(resolve => setTimeout(resolve, 50));
  } while (Date.now() < end);
  throw new Stop(code);
}
const native = steps({ until, Stop });
const web = [...native, ...preview({ until })];

function bind({ text }, definitions, location) {
  const matches = [];
  for (const [pattern, action] of definitions) {
    const result = typeof pattern === 'string' ? (pattern === text ? [text] : null) : pattern.exec(text);
    if (result) matches.push(s => action(s, ...result.slice(1)));
  }
  if (matches.length !== 1) throw Error(location + ' — ' + matches.length + ' definizioni per «' + text + '»');
  return { text, run: matches[0] };
}

for (const area of ['playbook', 'anteprima', 'integrazione', 'manuale']) {
  let scenarios = 0, cases = 0;
  const dir = new URL(area + '/', root);
  for (const file of readdirSync(dir).filter(name => name.endsWith('.feature')).sort()) {
    const uri = area + '/' + file;
    const parser = new Parser(new AstBuilder(newId), new GherkinClassicTokenMatcher());
    const doc = parser.parse(readFileSync(new URL(file, dir), 'utf8'));
    if (doc.feature?.language !== 'it') throw Error(uri + ' — lingua o funzionalità mancante');
    const expanded = compile(doc, uri, newId);
    const names = new Set();
    for (const { scenario } of doc.feature.children) {
      if (!scenario) continue;
      const id = scenario.name.split(' ')[0];
      if (!/^M-\d{3,4}$/.test(id) || ids.has(id)) throw Error(uri + ' — ID mancante o ripetuto ' + id);
      ids.add(id);
      scenarios++;
      if (!expanded.some(c => c.astNodeIds.includes(scenario.id))) throw Error(uri + ' — nessun esempio per ' + id);
    }
    for (const test of expanded) {
      const location = uri + ' — ' + test.name;
      if (names.has(test.name)) throw Error(location + ' — titolo duplicato');
      names.add(test.name);
      if (area !== 'manuale' && test.steps.some(s => s.argument)) throw Error(location + ' — argomento non gestito');
      const types = test.steps.map(s => s.type);
      if (types[0] !== 'Context' || !types.includes('Action') || types.at(-1) !== 'Outcome' ||
        [test.name, ...test.steps.map(s => s.text)].some(t => /<[^>]+>/.test(t))) throw Error(location + ' — caso incompleto');
      cases++;
      for (const step of test.steps) {
        const id = step.text.match(/per il comando "([a-z_-]+)"|relativa al comando "([a-z_-]+)"/);
        if (id) commands.set(id[1] ?? id[2], test);
      }
      if (area === 'manuale') continue;
      const definitions = area === 'playbook' ? native : area === 'integrazione' ? [...web, ...vagoSteps] : web;
      const actions = test.steps.map(step => bind(step, definitions, location));
      if (vago ? area === 'integrazione' : area === 'anteprima' || test.tags.some(t => t.name === '@comune')) {
        jobs.push({ location, actions, name: test.name, file, profile: test.tags.some(t => t.name === '@profilo') });
      }
    }
  }
  console.log(area, scenarios, 'scenari,', cases, 'casi espansi');
}

// Match the UI inventory against the application's actual command registry when in the checkout.
const keys = new URL('../../apps/desktop/src/keys.ts', root);
if (existsSync(keys)) {
  const { COMMANDS } = await import(keys.href);
  for (const spec of COMMANDS) {
    const test = commands.get(spec.id);
    if (!test || !test.steps.some(s => s.text.includes('"' + spec.title + '"') ||
      (spec.keys && s.text.includes('premo ' + spec.keys + ' per il comando')))) {
      throw Error('Aggiungere o aggiornare la prova UI del comando ' + spec.id);
    }
    commands.delete(spec.id);
  }
  if (commands.size) throw Error('Comandi UI da rivedere — ' + [...commands.keys()].join(', '));
  console.log('Comandi Mukade collegati a casi UI', COMMANDS.length);
} else console.log('Registro comandi assente fuori dal checkout. Confronto UI saltato.');

if (browserOnly || vago) {
  const selected = jobs.filter(j => !requested.length || requested.some(x => j.name.split(' ')[0] === x || j.file === x));
  for (const x of requested) {
    if (!selected.some(j => j.name.split(' ')[0] === x || j.file === x)) throw Error('Caso browser sconosciuto: ' + x);
  }
  const { createServer } = await import('vite');
  const { chromium } = await import('playwright');
  const server = await createServer({
    configFile: fileURLToPath(new URL('../../apps/desktop/vite.config.ts', root)),
    server: { host: '127.0.0.1', port: 0, strictPort: false, open: false, hmr: false },
    logLevel: 'error',
  });
  let browser;
  let failed = 0;
  try {
    await server.listen();
    const origin = 'http://127.0.0.1:' + server.httpServer.address().port;
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
    console.log('Chromium', browser.version(), '·', selected.length, 'casi');
    for (const job of selected) {
      const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
      page.setDefaultTimeout(7000);
      // Vite may still be transforming modules on the first load. UI steps keep their own timeout.
      page.setDefaultNavigationTimeout(30_000);
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      let current = 'avvio';
      const state = { page };
      try {
        await page.route('**/*', route =>
          new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
        if (job.profile) {
          const records = sampleRecords();
          if (new Set(records.map(r => r[0].sessionId)).size !== 2) throw Error('Profilo incompleto');
          const body = 'const records = ' + JSON.stringify(records) + ';\n' +
            readFileSync(new URL('./profilo.mjs', import.meta.url), 'utf8');
          await page.route('**/src/mock.ts', route => route.fulfill({ contentType: 'application/javascript', body }));
        }
        if (vago) {
          state.lab = lab();
          await state.lab.connect(page);
        }
        await page.goto(origin);
        for (const action of job.actions) {
          current = action.text;
          await action.run(state);
        }
        if (errors.length) throw Error(errors.join('\n'));
        console.log('PASS', job.name);
      } catch (error) {
        failed++;
        console.error('FAIL', job.location, '\n', current, '\n', error.message);
        if (vago) {
          const message = await page.getByRole('dialog').first().innerText({ timeout: 500 }).catch(() => '');
          if (message) console.error(message);
        }
      } finally {
        try { await page.close(); } finally { state.lab?.dispose(); }
      }
    }
  } finally {
    await browser?.close();
    await server.close();
  }
  console.log('Chromium — superati', selected.length - failed, 'su', selected.length, '· falliti', failed);
  if (failed) process.exitCode = 1;
}
