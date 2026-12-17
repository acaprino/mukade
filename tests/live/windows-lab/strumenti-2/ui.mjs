// Pilota la finestra vera di Mukade (WebView2) attraverso la sua porta di debug.
//   node ui.mjs PORTA passo passo ...    passi: vai=, premi=, spunta=, scrivi=etichetta|testo, attendi=, assente=, testo, foto=, pausa=, tasto=, chiudi, js=
import { createRequire } from 'node:module';
const { chromium } = createRequire('file:///D:/Projects/mukade/package.json')('playwright-core');
const [porta, ...passi] = process.argv.slice(2);
const ora = () => new Date().toLocaleTimeString('sv') + '.' + String(Date.now() % 1000).padStart(3, '0');
let browser, ultimo;
for (let i = 0; i < 60 && !browser; i++) {
  try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${porta}`, { timeout: 4000 }); } catch (e) { ultimo = e; await new Promise(r => setTimeout(r, 250)); }
}
if (!browser) { console.error('porta di debug chiusa:', String(ultimo).slice(0, 200)); process.exit(2); }
let page;
for (let i = 0; i < 80 && !page; i++) { page = browser.contexts()[0]?.pages().find(p => /tauri\.localhost/.test(p.url())); if (!page) await new Promise(r => setTimeout(r, 250)); }
page.setDefaultTimeout(20000);
const bottone = nome => page.getByRole('button', { name: nome, exact: true }).first();
let esito = 0;
for (const passo of passi) {
  const i = passo.indexOf('='), verbo = i < 0 ? passo : passo.slice(0, i), arg = i < 0 ? '' : passo.slice(i + 1);
  try {
    let detto = '';
    if (verbo === 'vai') await bottone(arg).click();
    else if (verbo === 'premi') await bottone(arg).click();
    else if (verbo === 'digita') await page.keyboard.type(arg);
    else if (verbo === 'spuntad') { await page.getByRole('dialog').locator('label', { hasText: arg }).first().click(); }
    else if (verbo === 'premid') await page.getByRole('dialog').getByRole('button', { name: arg, exact: true }).last().click();
    else if (verbo === 'spunta') {
      // La casella vera è nascosta da 1 px: si preme la sua etichetta, come fa una persona.
      const l = page.locator('label', { hasText: arg }).first(); await l.click(); await new Promise(r => setTimeout(r, 400));
      detto = 'ora ' + await l.evaluate(e => document.getElementById(e.htmlFor)?.checked);
    }
    else if (verbo === 'radio') await page.getByRole('dialog').locator('label', { hasText: arg }).first().click();
    else if (verbo === 'scrivi') { const [l, ...t] = arg.split('|'); await page.getByLabel(l).first().fill(t.join('|')); }
    else if (verbo === 'attendi') await page.getByText(arg).first().waitFor({ timeout: 60000 });
    else if (verbo === 'assente') await page.getByText(arg).first().waitFor({ state: 'hidden', timeout: 60000 });
    else if (verbo === 'testo') detto = '\n' + (await page.evaluate(() => document.body.innerText)).replace(/\n{2,}/g, '\n');
    else if (verbo === 'dialogo') detto = '\n' + (await page.getByRole('dialog').first().innerText().catch(() => '(nessun dialogo aperto)')).replace(/\n{2,}/g, '\n');
    else if (verbo === 'foto') await page.screenshot({ path: arg });
    else if (verbo === 'tasto') await page.keyboard.press(arg);
    else if (verbo === 'pausa') await new Promise(r => setTimeout(r, Number(arg)));
    else if (verbo === 'chiudi') await page.click('[data-window-control="close"]', { timeout: 5000 });
    else if (verbo === 'mouse') {
      // Un vero clic del mouse al centro dell'elemento: lo riceve ciò che sta sopra in quel punto.
      const r = await page.locator(arg).first().boundingBox(); const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
      detto = `(${Math.round(x)},${Math.round(y)}) sopra c'è ` + await page.evaluate(([x, y]) => { const e = document.elementFromPoint(x, y); return e?.closest('button')?.getAttribute('aria-label') ?? e?.tagName; }, [x, y]);
      await page.mouse.click(x, y);
    }
    else if (verbo === 'js') detto = JSON.stringify(await page.evaluate(arg));
    else throw new Error('passo sconosciuto');
    console.log(`${ora()} ok ${passo.slice(0, 160)}${detto ? ' -> ' + detto : ''}`);
  } catch (e) { esito = 1; console.log(`${ora()} ERRORE ${passo.slice(0, 160)}: ${String(e).split('\n').slice(0, 3).join(' ')}`); break; }
}
await browser.close().catch(() => undefined);
process.exit(esito);
