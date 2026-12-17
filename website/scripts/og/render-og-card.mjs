#!/usr/bin/env node
/**
 * Renders scripts/og/og-card.html into the 1200x630 social card PNG.
 *
 *   PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core \
 *   CHROMIUM_PATH=/path/to/chrome-headless-shell \
 *   bun scripts/og/render-og-card.mjs [out.png]
 *
 * The page is served from the website folder on a fake http origin so the local Inter and
 * JetBrains Mono fonts load (Chromium refuses @font-face over file://). It is captured at 2x and
 * downsampled with Lanczos for crisp 1x text, then written as a truecolor PNG.
 * Default output: public/og-v03.png. Use a new filename for every redesign so X refetches it.
 */

import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../..');
const out = path.resolve(process.argv[2] ?? path.join(root, 'public/og-v03.png'));

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? 'playwright-core');

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.otf': 'font/otf',
  '.woff2': 'font/woff2',
  '.webp': 'image/webp',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 2 });
  await page.route('http://og.local/**', async (route) => {
    const rel = decodeURIComponent(new URL(route.request().url()).pathname);
    const file = path.join(root, rel);
    if (!file.startsWith(root + path.sep)) return route.fulfill({ status: 403 });
    try {
      const body = await readFile(file);
      await route.fulfill({ status: 200, body, contentType: TYPES[path.extname(file)] ?? 'application/octet-stream' });
    } catch {
      await route.fulfill({ status: 404 });
    }
  });
  await page.goto('http://og.local/scripts/og/og-card.html', { waitUntil: 'networkidle' });
  await page.waitForSelector('body[data-ready="true"]');
  // Faces load lazily, so force every declared face before checking them.
  await page.evaluate(async () => {
    await Promise.all([...document.fonts].map((f) => f.load()));
    await document.fonts.ready;
  });
  const missing = await page.evaluate(() =>
    ['400', '500', '600', '700'].filter((w) => !document.fonts.check(`${w} 20px Inter`)),
  );
  if (missing.length) throw new Error(`Inter weights failed to load: ${missing.join(', ')}`);
  if (!(await page.evaluate(() => document.fonts.check('500 20px "JetBrains Mono"')))) {
    throw new Error('JetBrains Mono failed to load');
  }

  const shot = await page.locator('#card').screenshot({ type: 'png' });
  const png = await sharp(shot)
    .resize(1200, 630, { kernel: 'lanczos3' })
    .png({ compressionLevel: 9, adaptiveFiltering: true, palette: false })
    .toBuffer();
  await writeFile(out, png);
  const meta = await sharp(png).metadata();
  console.log(`${path.relative(process.cwd(), out)}: ${meta.width}x${meta.height}, ${(png.length / 1024).toFixed(0)} KB`);
} finally {
  await browser.close();
}
