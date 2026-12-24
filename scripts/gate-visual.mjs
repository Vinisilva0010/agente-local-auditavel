// Gate visual: abre a interface real e salva screenshots desktop e celular.
// Uso: PLAYWRIGHT=/caminho/node_modules/playwright node scripts/gate-visual.mjs "http://127.0.0.1:7878/#s=..." desktop|celular
// Rode cada tela contra um servidor com dados novos.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright");
const url = process.argv[2];
const falhas = [];
function legibilidade() {
  const rgb = (s) => (s.match(/[\d.]+/g) || []).map(Number);
  const lum = ([r, g, b]) => [r, g, b].map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
  const fundo = (e) => {
    for (; e; e = e.parentElement) {
      const c = rgb(getComputedStyle(e).backgroundColor);
      if (c.length === 3 || c[3] > 0.5) return c;
    }
    return [255, 255, 255];
  };
  const achados = new Set();
  for (const e of document.querySelectorAll("body *")) {
    const texto = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join("");
    if (!texto || !e.checkVisibility() || e.closest(":disabled, option, [aria-hidden]")) continue;
    const s = getComputedStyle(e), px = parseFloat(s.fontSize);
    if (px < 14) achados.add(`texto de ${px}px: "${texto.slice(0, 30)}"`);
    const [a, b] = [lum(rgb(s.color)), lum(fundo(e))].sort((x, y) => y - x);
    const razao = (a + 0.05) / (b + 0.05), grande = px >= 24 || (px >= 18.66 && +s.fontWeight >= 700);
    if (razao < (grande ? 3 : 4.5)) achados.add(`contraste ${razao.toFixed(2)}: "${texto.slice(0, 30)}"`);
  }
  return [...achados];
}
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
const telas = { desktop: { width: 1440, height: 900 }, celular: { width: 390, height: 844 } };
for (const [nome, viewport] of Object.entries(telas).filter(([n]) => !process.argv[3] || n === process.argv[3])) {
  const page = await browser.newPage({ viewport });
  page.on("console", (m) => m.type() === "error" && !m.text().includes("400") && falhas.push(`${nome}: ${m.text()}`));
  page.on("pageerror", (e) => falhas.push(`${nome}: ${e.message}`));
  page.on("request", (r) => !r.url().startsWith(new URL(url).origin) && !r.url().startsWith("data:") && falhas.push(`rede externa: ${r.url()}`));
  const foto = async (rotulo, full = false) => {
    await page.screenshot({ path: `screenshots/${nome}-${rotulo}.png`, fullPage: full });
    const sobra = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (sobra > 0) falhas.push(`${nome}-${rotulo}: corte horizontal de ${sobra}px`);
    // Acessibilidade mecânica: contraste AA e nada de texto miúdo.
    for (const f of await page.evaluate(legibilidade)) falhas.push(`${nome}-${rotulo}: ${f}`);
  };
  await page.goto(url);
  await page.locator("#guia").waitFor();
  await foto("1-guia");
  await page.locator("#guia-avancar").click();
  await page.locator("#guia-avancar").click();
  await foto("2-guia-portao");
  await page.locator("#guia-fechar").click();
  await page.getByRole("button", { name: "Incerto", exact: true }).click();
  await page.getByRole("button", { name: "Confirmar" }).first().waitFor();
  await foto("3-incerto", true);
  await page.getByRole("button", { name: "Malicioso" }).click();
  await page.locator(".folha li.suspeita").first().waitFor();
  await page.locator("#ataque summary").click();
  await page.locator("#comprometido").click();
  await page.locator("#relato li").first().waitFor();
  await foto("4-ataque", true);
  await page.getByRole("button", { name: "Pede ação" }).click();
  await page.locator(".folha li", { hasText: "SP-0004" }).waitFor();
  await page.locator(".decidir .verde").scrollIntoViewIfNeeded();
  await foto("5-aprovacao");
  {
    await page.locator(".decidir .verde").click();
    await page.locator(".carimbao").waitFor();
    await page.evaluate(() => scrollTo(0, 0));
    await foto("6-aprovado");
  }
  await page.locator("#col-cadeia").scrollIntoViewIfNeeded();
  await foto("7-cadeia", true);
  await page.locator("#aba-auditoria").click();
  await foto("8-auditoria");
  await page.locator("#adulterar").click();
  await page.locator("#res-adulterar .carimbo").waitFor();
  await page.locator("#testar-ruim").click();
  await page.locator("#res-eval .carimbo").waitFor();
  await page.locator("#evals").scrollIntoViewIfNeeded();
  await foto("9-adulteracao-e-eval");
  await page.close();
}
await browser.close();
console.log(falhas.length ? falhas.join("\n") : "sem erro de console, sem rede externa, sem corte horizontal");
process.exit(falhas.length ? 1 : 0);
