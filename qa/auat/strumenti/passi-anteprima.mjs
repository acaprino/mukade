// Only called by the isolated browser suite. No preview shortcuts are registered in AUAT.
export default ({ until }) => {
  const role = (s, type, name) => s.page.getByRole(type, { name, exact: true });
  const button = (s, name) => role(s, 'button', name).first();
  const chat = s => role(s, 'main', 'Chat');
  return [
    [/^filtro le copie per "(.+)"$/, (s, text) => role(s, 'searchbox', 'Filter the harnesses and their copies').fill(text)],
    [/^filtro i plugin per "(.+)"$/, (s, text) => role(s, 'searchbox', 'Filter plugins').fill(text)],
    [/^l'anteprima con il guasto "(no-cli|port-taken)"$/, async (s, fault) => {
      await s.page.goto(new URL('?mock=' + fault, s.page.url()).href);
      await button(s, 'Sessions').waitFor();
    }],
    [/^l'anteprima nella sezione "([^"]+)"$/, async (s, name) => {
      await button(s, name).click();
      await role(s, 'main', name).waitFor();
    }],
    ['la sessione live con due subagenti e un fork', async s => {
      await role(s, 'tree', 'Sessions').getByRole('treeitem', { name: 'Hop carries subagents to Codex', expanded: true, selected: true }).focus();
      await role(s, 'button', 'Hop…').waitFor();
    }],
    [/^scelgo nella barra laterale la voce che inizia con "([^"]+)"$/, (s, name) =>
      s.page.getByRole('navigation').getByRole('button').filter({ hasText: new RegExp('^' + name) }).first().click()],
    [/^la pagina segnala "([^"]+)"$/, (s, text) => s.page.getByRole('main').getByText(text).first().waitFor()],
    ['il registro di Ask contiene solo la domanda corretta e una risposta simulata', async s => {
      const log = role(s, 'log', 'Ask about this session');
      await until('SCAMBIO_ASK', async () => {
        const text = await log.innerText();
        return !text.includes('Quali test?') && text.split('Quali test mancano?').length === 2 &&
          text.split('Browser preview only. Open the desktop app to ask the selected harness about your session.').length === 2;
      }, { timeout: 15_000 });
    }],
    [/^il dialogo contiene "([^"]+)"$/, (s, text) =>
      s.page.getByRole('dialog').getByText(text).first().waitFor()],
    [/^il piano (include|esclude) "([^"]+)"$/, async (s, mode, text) => {
      const plan = role(s, 'region', 'Plan · nothing is written yet');
      await plan.waitFor();
      await until('PIANO_INATTESO', async () => (await plan.innerText()).includes(text) === (mode === 'include'));
    }],
    ['la sala hop-review aperta in lettura', async s => {
      await button(s, 'Chat').click();
      await role(s, 'heading', 'hop-review').waitFor();
      await role(s, 'textbox', 'Join to write, as').waitFor();
    }],
    [/^la cronologia della sala contiene una sola volta "([^"]+)"$/, async (s, text) => {
      const log = chat(s).getByRole('log', { name: 'Conversation' });
      await until('MESSAGGIO_NON_UNICO', async () => (await log.innerText()).split(text).length === 2);
    }],
    [/^imposto l'ascolto a "([^"]+)" secondi$/, (s, n) => role(s, 'spinbutton', 'Listen after each turn · seconds').fill(n)],
    [/^il registro elenca la copia "([^"]+)"$/, (s, text) =>
      role(s, 'table', 'Installed copies').getByRole('cell', { name: text, exact: true }).first().waitFor()],
    [/^seleziono la casella "([^"]+)"$/, (s, name) => role(s, 'checkbox', name).press('Space')],
    [/^riduco la finestra a (\d+) per (\d+)$/, (s, w, h) => s.page.setViewportSize({ width: Number(w), height: Number(h) })],
    ['la pagina non scorre orizzontalmente', async s => {
      await until('OVERFLOW', () => s.page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
    }],
    ['il registro contiene soltanto il profilo Pi', async s => {
      await button(s, 'Plugins').click();
      await button(s, 'Add harness').click();
      const drawer = role(s, 'dialog', 'Add a harness');
      await until('PI_NON_TROVATO', async () => await drawer.getByRole('textbox', { name: 'Name' }).inputValue() === 'Pi');
      await drawer.getByRole('button', { name: 'Add harness', exact: true }).click();
      await s.page.getByText('Now add a plugin', { exact: true }).waitFor();
    }],
  ];
};
