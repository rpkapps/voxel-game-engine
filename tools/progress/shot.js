// Screenshot a local HTML file to PNG with the preinstalled Playwright Chromium.
// Usage: node tools/progress/shot.js IN.html OUT.png
const { chromium } = require('playwright');
const path = require('path');

(async () => {
  const [inp, out] = process.argv.slice(2);
  if (!inp || !out) { console.error('usage: shot.js IN.html OUT.png'); process.exit(2); }
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1424, height: 900 }, deviceScaleFactor: 2 });
  await page.goto('file://' + path.resolve(inp));
  const root = await page.$('.viz-root');
  await root.screenshot({ path: out });
  await browser.close();
  console.log(JSON.stringify({ png: path.resolve(out) }));
})().catch((e) => { console.error(e); process.exit(1); });
