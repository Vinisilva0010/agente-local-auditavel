// Gate visual: abre a interface real e salva screenshots desktop e celular.
// Uso: PLAYWRIGHT=/caminho/node_modules/playwright node scripts/gate-visual.mjs "http://127.0.0.1:7878/#s=..."
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright");
const url = process.argv[2];
const falhas = [];
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
for (const [nome, viewport] of [["desktop", { width: 1440, height: 900 }], ["celular", { width: 390, height: 844 }]]) {
  const page = await browser.newPage({ viewport });
  page.on("console", (m) => m.type() === "error" && !m.text().includes("400") && falhas.push(`${nome}: ${m.text()}`));
  page.on("pageerror", (e) => falhas.push(`${nome}: ${e.message}`));
  page.on("request", (r) => !r.url().startsWith(new URL(url).origin) && !r.url().startsWith("data:") && falhas.push(`rede externa: ${r.url()}`));
  const foto = async (rotulo, full = false) => {
    await page.screenshot({ path: `screenshots/${nome}-${rotulo}.png`, fullPage: full });
    const sobra = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (sobra > 0) falhas.push(`${nome}-${rotulo}: corte horizontal de ${sobra}px`);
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
  if (nome === "desktop") {
    await page.locator(".decidir .verde").click();
    await page.locator(".carimbao").waitFor();
    await page.evaluate(() => scrollTo(0, 0));
    await foto("6-aprovado");
  }
  await page.locator("#col-cadeia").scrollIntoViewIfNeeded();
  await foto("7-cadeia", true);
  await page.locator("#aba-auditoria").click();
  await foto("8-auditoria");
  await page.close();
}
await browser.close();
console.log(falhas.length ? falhas.join("\n") : "sem erro de console, sem rede externa, sem corte horizontal");
process.exit(falhas.length ? 1 : 0);
