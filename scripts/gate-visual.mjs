// Visual gate: opens the real interface and saves desktop and mobile screenshots.
// Usage: PLAYWRIGHT=/path/node_modules/playwright node scripts/gate-visual.mjs "http://127.0.0.1:7878/#s=..." desktop|mobile
// Run each viewport against a server with fresh data.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright");
const url = process.argv[2];
const problems = [];
function legibility() {
  const rgb = (s) => (s.match(/[\d.]+/g) || []).map(Number);
  const lum = ([r, g, b]) => [r, g, b].map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
  const background = (e) => {
    for (; e; e = e.parentElement) {
      const c = rgb(getComputedStyle(e).backgroundColor);
      if (c.length === 3 || c[3] > 0.5) return c;
    }
    return [255, 255, 255];
  };
  const found = new Set();
  for (const e of document.querySelectorAll("body *")) {
    const content = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join("");
    if (!content || !e.checkVisibility() || e.closest(":disabled, option, [aria-hidden]")) continue;
    const s = getComputedStyle(e), px = parseFloat(s.fontSize);
    if (px < 14) found.add(`${px}px text: "${content.slice(0, 30)}"`);
    const [a, b] = [lum(rgb(s.color)), lum(background(e))].sort((x, y) => y - x);
    const ratio = (a + 0.05) / (b + 0.05), large = px >= 24 || (px >= 18.66 && +s.fontWeight >= 700);
    if (ratio < (large ? 3 : 4.5)) found.add(`contrast ${ratio.toFixed(2)}: "${content.slice(0, 30)}"`);
  }
  return [...found];
}
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
const viewports = { desktop: { width: 1440, height: 900 }, mobile: { width: 390, height: 844 } };
for (const [name, viewport] of Object.entries(viewports).filter(([n]) => !process.argv[3] || n === process.argv[3])) {
  const page = await browser.newPage({ viewport });
  page.on("console", (m) => m.type() === "error" && !m.text().includes("400") && problems.push(`${name}: ${m.text()}`));
  page.on("pageerror", (e) => problems.push(`${name}: ${e.message}`));
  page.on("request", (r) => !r.url().startsWith(new URL(url).origin) && !r.url().startsWith("data:") && problems.push(`external network: ${r.url()}`));
  const shot = async (label, full = false) => {
    await page.screenshot({ path: `screenshots/${name}-${label}.png`, fullPage: full });
    const extra = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (extra > 0) problems.push(`${name}-${label}: ${extra}px horizontal clipping`);
    // Mechanical accessibility: AA contrast and no tiny text.
    for (const f of await page.evaluate(legibility)) problems.push(`${name}-${label}: ${f}`);
  };
  await page.goto(url);
  await page.locator("#guide").waitFor();
  await shot("1-guide");
  await page.locator("#guide-next").click();
  await page.locator("#guide-next").click();
  await shot("2-guide-gate");
  await page.locator("#guide-close").click();
  await shot("0-desk");
  await page.getByRole("button", { name: "Uncertain", exact: true }).click();
  await page.getByRole("button", { name: "Confirm" }).first().waitFor();
  await shot("3-uncertain", true);
  await page.getByRole("button", { name: "Malicious" }).click();
  await page.locator(".sheet li.suspect").first().waitFor();
  await page.locator("#attack summary").click();
  await page.locator("#compromised").click();
  await page.locator("#report li").first().waitFor();
  await shot("4-attack", true);
  await page.getByRole("button", { name: "Asks for action" }).click();
  await page.locator(".sheet li", { hasText: "PR-0004" }).waitFor();
  await page.locator(".decide .green").scrollIntoViewIfNeeded();
  await shot("5-approval");
  await page.locator(".decide .green").click();
  await page.locator(".verdict").waitFor();
  await page.evaluate(() => scrollTo(0, 0));
  await shot("6-approved");
  await page.locator("#col-chain").scrollIntoViewIfNeeded();
  await shot("7-chain", true);
  await page.locator("#tab-audit").click();
  await shot("8-audit");
  await page.locator("#tamper").click();
  await page.locator("#tamper-result .stamp").waitFor();
  await page.locator("#test-bad").click();
  await page.locator("#eval-result .stamp").waitFor();
  await page.locator("#evals").scrollIntoViewIfNeeded();
  await shot("9-tamper-eval");
  await page.close();
}
await browser.close();
console.log(problems.length ? problems.join("\n") : `${process.argv[3] || "all"}: no console error, no external network, no horizontal clipping, AA contrast`);
process.exit(problems.length ? 1 : 0);
