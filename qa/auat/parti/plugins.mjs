import fs from 'node:fs';
import { outside, prepare } from './profilo-plugin.mjs';

const unlisted = s => s.page.getByRole('list', { name: 'Plugins installed, not in your list' });
const add = (s, name) => unlisted(s).getByRole('button', { name: 'Add to my list · ' + name, exact: true });
// Both the table and the narrow window's cards have this label.
const listed = (s, name) => s.page.getByLabel('Your plugins on your harnesses', { exact: true })
  .getByRole('button', { name, exact: true });
const checking = s => s.page.getByText('Checking sources and harnesses…', { exact: true });
const pending = s => fs.existsSync(s.signal('richiesta')) && !fs.existsSync(s.signal('risposta'));
const release = s => fs.rmSync(s.signal('attendi'), { force: true });
const read = (s, name) => JSON.parse(fs.readFileSync(s.pluginData(name), 'utf8'));

export default function pluginSteps({ Stop, until }) {
  async function addAll(s, names) {
    s.times = [];
    try {
      for (const name of names) {
        const button = add(s, name);
        s.clickStart = performance.now();
        await button.click();
        await listed(s, name).waitFor();
        await button.waitFor({ state: 'detached' });
        s.times.push(performance.now() - s.clickStart);
      }
    } finally { release(s); }
  }
  async function saved(s, names) {
    for (const name of names) await listed(s, name).waitFor();
    const { plugins } = read(s, 'registry.json');
    for (const name of names) {
      const copies = plugins.filter(p => p.name === name);
      if (copies.length !== 1 || !copies[0].targets.includes('codex') || await add(s, name).count()) {
        throw new Stop('PLUGIN_NON_SALVATO_SU_CODEX');
      }
    }
  }
  return [
    ['un profilo di prova con 29 plugin in lista e 4 harness', s => prepare(s, Stop)],
    ['vedo i cinque plugin installati in Codex ancora fuori lista', async s => {
      await s.page.getByText('29 plugins · 4 harnesses', { exact: true }).waitFor();
      for (const name of outside) await add(s, name).waitFor();
      if (await unlisted(s).getByRole('listitem').count() !== 5) throw new Stop('ELENCO_INIZIALE_ERRATO');
    }],
    ['che Codex tarda a rispondere a una nuova scansione', s => { fs.writeFileSync(s.signal('attendi'), ''); }],
    [/^scelgo "Add to my list" per "(.+)"$/, (s, name) => addAll(s, [name])],
    [/^"(.+)" compare una sola volta nella mia lista su Codex$/, (s, name) => saved(s, [name])],
    ['restano quattro plugin fuori lista', async s => {
      if (await unlisted(s).getByRole('listitem').count() !== 4) throw new Stop('PLUGIN_RIMANENTI_ERRATI');
    }],
    [/^aggiungo in successione "(.+)"$/, (s, names) => addAll(s, names.split(', '))],
    [/^ogni aggiunta si completa entro (\d+) secondi$/, (s, seconds) => {
      const max = Math.max(...s.times);
      if (max > Number(seconds) * 1000) throw new Stop('AGGIUNTA_CONSECUTIVA_LENTA');
      return { aggiunte: s.times.length, massimo_ms: Math.ceil(max) };
    }],
    ['tutti e cinque compaiono una sola volta nella mia lista su Codex', s => saved(s, outside)],
    ['non resta nessun plugin fuori lista', s => unlisted(s).waitFor({ state: 'detached' })],
    [/^entro (\d+) secondi vedo "(.+)" in lista e posso aggiungere "(.+)"$/, async (s, seconds, name, next) => {
      await add(s, next).click({ trial: true });
      const ms = performance.now() - s.clickStart;
      if (ms > Number(seconds) * 1000) throw new Stop('AGGIUNTA_LENTA');
      await saved(s, [name]);
      return { aggiunta_ms: Math.ceil(ms) };
    }],
    ['Codex non ha ricevuto una nuova richiesta di scansione', s => {
      if (fs.existsSync(s.signal('richiesta'))) throw new Stop('NUOVA_SCANSIONE_CODEX');
    }],
    ['attivo la sincronizzazione automatica', async s => {
      await s.page.getByText('Automatic sync', { exact: true }).click();
      await s.page.getByText('Sync my list on startup and every hour while Mukade is open', { exact: true }).click();
      await checking(s).waitFor();
      await until('SINCRONIZZAZIONE_NON_AVVIATA', () => pending(s));
    }],
    [/^chiedo di aggiungere "(.+)" prima della risposta di Codex$/, async (s, name) => {
      try {
        const button = add(s, name);
        await button.click();
        await until('AGGIUNTA_NON_IN_CODA', async () => await button.getAttribute('aria-busy') === 'true');
        if (!pending(s)) throw new Stop('CODEX_HA_GIA_RISPOSTO');
      } finally { release(s); }
    }],
    ['non vedo errori di blocco del registro o di attesa della CLI', async s => {
      const error = s.page.getByText(/Registry is busy|did not answer plugins|revision changed/i);
      if (await error.first().isVisible()) throw new Stop('CONFLITTO_REGISTRO_PLUGIN');
    }],
    [/^filtro i plugin per "(.+)" mentre Codex sta ancora lavorando$/, async (s, name) => {
      if (!pending(s)) throw new Stop('CODEX_HA_GIA_RISPOSTO');
      s.filterStart = performance.now();
      await s.page.getByRole('searchbox', { name: 'Filter plugins' }).fill(name);
    }],
    [/^entro (\d+) secondo vedo solo "(.+)" prima che Codex risponda$/, async (s, seconds, name) => {
      try {
        await s.page.getByText('1 of 29 plugins · 4 harnesses', { exact: true }).waitFor();
        await listed(s, name).waitFor();
        const ms = performance.now() - s.filterStart;
        if (ms > Number(seconds) * 1000) throw new Stop('FILTRO_LENTO');
        if (!pending(s) || !await checking(s).isVisible()) throw new Stop('FILTRO_DOPO_SINCRONIZZAZIONE');
        return { filtro_ms: Math.ceil(ms) };
      } finally { release(s); }
    }],
    ['la sincronizzazione termina quando Codex risponde', async s => {
      await until('CODEX_NON_HA_RISPOSTO', () => fs.existsSync(s.signal('risposta')));
      await checking(s).waitFor({ state: 'hidden' });
      const status = read(s, 'sync-status.json');
      if (!status.targets.codex?.checked || status.errors !== 0) throw new Stop('SINCRONIZZAZIONE_INCOMPLETA');
    }],
  ];
}
