// What each sentence of playbook/ does in Mukade. The conversation comes from the invented profile (setup.mjs, seed).
import { SAMPLE } from './setup.mjs';
import pluginSteps from './parti/plugins.mjs';

export default ({ Stop, until, windows, press, mouse }) => {
  const button = (s, name) => s.page.getByRole('button', { name, exact: true }).first();
  const main = (s, name) => s.page.getByRole('main', { name, exact: true });
  const theme = (s) => s.page.evaluate(() => getComputedStyle(document.documentElement).colorScheme);
  const width = (s) => s.page.evaluate(() => window.outerWidth);
  const list = (s) => s.page.getByRole('tree', { name: 'Sessions' });
  const sample = (s) => list(s).getByRole('treeitem', { name: SAMPLE.title });
  const filter = (s) => s.page.getByRole('searchbox', { name: 'Filter sessions' });
  const control = (s, name) => s.page.locator(`[data-window-control="${name}"]`);

  const exact = (s, role, name) => s.page.getByRole(role, { name, exact: true });
  const field = (s, name) => exact(s, 'searchbox', name);
  const visible = (s, text) => s.page.getByText(text, { exact: true }).filter({ visible: true }).first();
  const dialog = (s, name) => exact(s, 'dialog', name);
  const pressed = (s, name) => s.page.getByRole('button', { name, exact: true, pressed: true });
  const status = (s, name, state) => until('STATO_PULSANTE', async () => {
    const target = button(s, name);
    return await target.isVisible() && (await target.isEnabled()) === (state === 'abilitato');
  });
  return [
    [/^attivo il pulsante "([^"]+)"$/, (s, name) => button(s, name).click()],
    [/^vedo il pulsante "([^"]+)" (abilitato|disabilitato)$/, async (s, name, state) => { await status(s, name, state); }],
    [/^è selezionato il pulsante "([^"]+)"$/, (s, name) => pressed(s, name).first().waitFor()],
    [/^vedo il testo "([^"]+)"$/, (s, text) => visible(s, text).waitFor()],
    [/^vedo il titolo "([^"]+)"$/, (s, name) => exact(s, 'heading', name).first().waitFor()],
    [/^vedo il dialogo "([^"]+)"$/, (s, name) => dialog(s, name).waitFor()],
    [/^il dialogo "([^"]+)" è chiuso$/, (s, name) => dialog(s, name).waitFor({ state: 'hidden' })],
    [/^il focus è sulla ricerca "([^"]+)"$/, async (s, name) => {
      await until('FOCUS_RICERCA', () => field(s, name).evaluate(el => el === document.activeElement));
    }],
    [/^cerco la frase "([^"]+)" in "([^"]+)"$/, (s, text, name) => field(s, name).fill('"' + text + '"')],
    [/^svuoto la ricerca "([^"]+)"$/, (s, name) => field(s, name).fill('')],
    [/^la ricerca "([^"]+)" contiene "([^"]*)"$/, async (s, name, value) => {
      await until('VALORE_RICERCA', async () => await field(s, name).inputValue() === value);
    }],
    [/^scrivo "([^"]*)" nel campo "([^"]+)"$/, (s, value, name) => exact(s, 'textbox', name).fill(value)],
    [/^il campo "([^"]+)" contiene "([^"]*)"$/, async (s, name, value) => {
      await until('VALORE_CAMPO', async () => await exact(s, 'textbox', name).inputValue() === value);
    }],
    [/^scelgo il comando "([^"]+)"$/, async (s, name) => {
      await exact(s, 'combobox', 'Type a command').fill(name);
      await exact(s, 'option', name).click();
      await dialog(s, 'Type a command').waitFor({ state: 'hidden' });
    }],
    [/^scelgo la voce "([^"]+)" del menu$/, (s, name) => exact(s, 'menuitem', name).click()],
    [/^il menu propone "([^"]+)"$/, (s, name) => exact(s, 'menuitem', name).waitFor()],
    [/^apro la voce "([^"]+)" nell'indice$/, (s, name) => exact(s, 'treeitem', name).click()],
    [/^la voce "([^"]+)" è selezionata nell'indice$/, (s, name) => s.page.getByRole('treeitem', { name, exact: true, selected: true }).waitFor()],
    ['che la sessione di prova è in Overview', async (s) => {
      await button(s, 'Sessions').click();
      await filter(s).fill('');
      await sample(s).click();
      await button(s, 'Overview').click();
      await pressed(s, 'Overview').waitFor();
    }],
    ['la sessione di prova è ancora selezionata', (s) => list(s).getByRole('treeitem', { name: SAMPLE.title, selected: true }).waitFor()],
    ['nei dettagli leggo ID e percorso del file di prova', async (s) => {
      const area = main(s, 'Sessions');
      await area.getByText(SAMPLE.id, { exact: true }).waitFor();
      await area.getByText(SAMPLE.id + '.jsonl').first().waitFor();
    }],
    ['il record nativo contiene il messaggio iniziale di prova', async (s) => {
      const json = s.page.getByLabel('Native records', { exact: true });
      await until('RECORD_NATIVO', async () => (await json.innerText()).includes(SAMPLE.title));
    }],
    ['il filtro non lascia alcuna riga', async (s) => {
      const query = await filter(s).inputValue();
      await visible(s, 'No session matches “' + query + '”').waitFor();
      await list(s).getByRole('treeitem').first().waitFor({ state: 'hidden' });
    }],
    ['la ricerca globale non ha risultati', (s) => dialog(s, 'Search everything').getByRole('status').filter({ hasText: /^Nothing found\./ }).waitFor()],
    ['il risultato globale corrisponde alla sessione di prova', (s) => dialog(s, 'Search everything').getByText(SAMPLE.title, { exact: true }).first().waitFor()],
    ['le due conversazioni di prova sono visibili', async (s) => {
      await sample(s).waitFor();
      await list(s).getByRole('treeitem', { name: SAMPLE.other }).waitFor();
    }],
    ['scelgo la seconda conversazione', (s) => list(s).getByRole('treeitem', { name: SAMPLE.other }).click()],
    ['leggo solo la risposta della seconda conversazione', async (s) => {
      await visible(s, SAMPLE.otherAnswer).waitFor();
      await visible(s, SAMPLE.answer).waitFor({ state: 'hidden' });
    }],
    ...pluginSteps({ Stop, until }),
    ['il requisito di versione per Quick launch', ({ app }) => {
      if (app?.version === 'v0.1.24') throw new Stop('BLOCKED_REQUIRES_QUICK_LAUNCH');
    }],
    ['Mukade aperto', async (s) => {
      // AUAT shares a session across units. The first-use cases need their original empty registry.
      if (s.envBeforePlugins) {
        s.env = s.envBeforePlugins;
        delete s.envBeforePlugins;
        await s.restart();
      }
      await button(s, 'Sessions').waitFor();
    }],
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
    ['resta solo la conversazione di prova', async (s) => {
      await main(s, 'Sessions').getByText(/\b1 shown\b/).first().waitFor();
      await until('CONVERSAZIONE_NON_UNICA', async () =>
        await sample(s).isVisible() && (await list(s).getByRole('treeitem').count()) === 1);
    }],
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
