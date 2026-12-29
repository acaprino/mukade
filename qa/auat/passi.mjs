// What each sentence of playbook/ does in Mukade. The conversation comes from the invented profile (app.mjs, seed).
import { SAMPLE } from './app.mjs';

export default ({ Stop, until, windows, press, mouse }) => {
  const button = (s, name) => s.page.getByRole('button', { name, exact: true }).first();
  const main = (s, name) => s.page.getByRole('main', { name, exact: true });
  const theme = (s) => s.page.evaluate(() => getComputedStyle(document.documentElement).colorScheme);
  const width = (s) => s.page.evaluate(() => window.outerWidth);
  const list = (s) => s.page.getByRole('tree', { name: 'Sessions' });
  const sample = (s) => list(s).getByRole('treeitem', { name: SAMPLE.title });
  const filter = (s) => s.page.getByRole('searchbox', { name: 'Filter sessions' });
  const control = (s, name) => s.page.locator(`[data-window-control="${name}"]`);

  return [
    ['Mukade aperto', (s) => button(s, 'Sessions').waitFor()],
    [/^apro la sezione "(.+)"$/, (s, name) => button(s, name).click()],
    [/^vedo la pagina "(.+)"$/, (s, name) => main(s, name).waitFor()],
    [/^premo il tasto "(.+)"$/, (s, key) => s.page.keyboard.press(key)],
    [/^cerco "(.+)" nel manuale$/, (s, text) => main(s, 'Help').getByRole('searchbox', { name: 'Search all guides' }).fill(text)],
    [/^il manuale mostra risultati su "(.+)"$/, async (s, text) => ({
      risultati: await until('NESSUN_RISULTATO', () => main(s, 'Help').getByLabel('Search results').getByText(text).count(), { timeout: 15_000 }),
    })],
    ['cambio tema dalla barra del titolo', async (s) => {
      s.before = await theme(s);
      await s.page.getByRole('button', { name: /^Switch to (light|dark)$/ }).click();
    }],
    ['il tema è diverso da prima', async (s) => {
      s.chosen = await until('TEMA_NON_CAMBIATO', async () => { const now = await theme(s); return now !== s.before && now; });
    }],
    ['chiudo Mukade, senza lasciare processi, e lo riapro', (s) => s.restart()],
    ['il tema è quello scelto', async (s) => { if (await theme(s) !== s.chosen) throw new Stop('TEMA_PERSO'); }],

    ["l'elenco delle conversazioni aperto e senza filtri", async (s) => {
      await button(s, 'Sessions').click();
      await filter(s).fill(''); // first: under a filter that matches nothing there is no list to wait for
      await sample(s).waitFor();
    }],
    ['scelgo la conversazione di prova', (s) => sample(s).click()],
    [/^apro la scheda "(.+)"$/, (s, name) => button(s, name).click()],
    ['vedo la risposta della conversazione di prova', (s) => s.page.getByText(SAMPLE.answer).first().waitFor()],
    [/^filtro l'elenco con "(.+)"$/, (s, text) => filter(s).fill(text)],
    ['resta solo la conversazione di prova', async (s) => {
      await s.page.getByText('1 shown').first().waitFor();
      if (await sample(s).count() !== 1) throw new Stop('CONVERSAZIONE_NASCOSTA');
    }],
    ['non resta nessuna conversazione', (s) => until('FILTRO_NON_APPLICATO', async () => await sample(s).count() === 0).then(() => {})],
    ['scelgo "Scan folder…" dal menu per aggiungere conversazioni', async (s) => {
      s.open = await windows(s);
      await button(s, 'Add sessions').click();
      await s.page.getByRole('menuitem', { name: /^Scan folder/ }).click();
    }],
    ['si apre la finestra di Windows per scegliere una cartella', async (s) => {
      s.choice = await until('SCELTA_NON_APERTA', async () => (await windows(s)).find((one) => !s.open.includes(one)));
    }],
    ['premo Annulla nella finestra di Windows', (s) => press(s, s.choice, 2)], // IDCANCEL
    ['la finestra di Windows si chiude', async (s) => { await until('SCELTA_NON_CHIUSA', async () => !(await windows(s)).includes(s.choice)); }],
    ['Mukade risponde ancora quando scelgo la conversazione di prova', (s) => sample(s).click()],

    ['Mukade in una finestra non ingrandita', async (s) => { await control(s, 'maximize').waitFor(); s.wide = await width(s); }],
    ['faccio clic con il mouse vero su Ingrandisci', (s) => mouse(control(s, 'maximize'))],
    ['la finestra riempie lo schermo', async (s) => { await until('NON_INGRANDITA', async () => await width(s) >= await s.page.evaluate(() => screen.availWidth), { timeout: 10_000 }); }],
    ['faccio clic con il mouse vero su Ripristina', (s) => mouse(control(s, 'restore'))], // the same button: its name follows the window
    ['la finestra torna larga come prima', async (s) => { await until('NON_RIPRISTINATA', async () => await width(s) === s.wide, { timeout: 10_000 }); }],
  ];
};
