#!/usr/bin/env node
/**
 * Verifies the universal utility preset stage end to end.
 *
 *   1. every single-render utility page in src/content/docs/utilities has a manifest entry in
 *      src/data/utility-presets.json (and the manifest has no stale entries)
 *   2. the shipped WASM bundle (public/wasm) accepts every page's preset spec, which runs each
 *      preset class string through iss_core::parse_classes, and renders every preset in two
 *      looks without a trap
 *   3. with `--built`, every built utilities/<slug>/index.html carries interactive controls:
 *      a live ISS canvas or a multi-frame preset pill row, so zero pages stay static
 *
 * Usage: node scripts/verify-utility-presets.mjs [--built]
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const site = path.resolve(here, '..');
const docsDir = path.join(site, 'src/content/docs/utilities');
const manifest = JSON.parse(fs.readFileSync(path.join(site, 'src/data/utility-presets.json'), 'utf8'));

const fail = (msg) => {
  console.error(`FAIL: ${msg}`);
  process.exit(1);
};

// ---- 1. coverage ------------------------------------------------------------------------
const pages = fs
  .readdirSync(docsDir)
  .filter((f) => f.endsWith('.mdx') && f !== 'index.mdx')
  .map((f) => ({ slug: f.replace(/\.mdx$/, ''), src: fs.readFileSync(path.join(docsDir, f), 'utf8') }));

const kindOf = (src) =>
  src.includes('<IssLiveCanvas') ? 'live' : src.includes('frames=') ? 'frames' : 'single';
const byKind = { live: [], frames: [], single: [] };
for (const p of pages) byKind[kindOf(p.src)].push(p.slug);

const missing = byKind.single.filter((s) => !manifest.pages[s]);
const stale = Object.keys(manifest.pages).filter((s) => !byKind.single.includes(s));
if (missing.length) fail(`single-render pages without a preset entry: ${missing.join(', ')}`);
if (stale.length) fail(`manifest entries without a single-render page: ${stale.join(', ')}`);
for (const [slug, page] of Object.entries(manifest.pages)) {
  if (page.presets.length < 2) fail(`${slug}: needs at least 2 presets`);
  if (page.presets.some((p) => /\u2014/.test(p.label + p.classes + (p.note ?? '')))) fail(`${slug}: em dash in copy`);
}
console.log(
  `coverage: ${pages.length} utility pages = ${byKind.live.length} bespoke live + ${byKind.frames.length} multi-frame + ${byKind.single.length} universal presets (0 missing, 0 stale)`,
);

// ---- 2. WASM parse + render ---------------------------------------------------------------
const wasmDir = path.join(site, 'public/wasm');
const mod = await import(pathToFileURL(path.join(wasmDir, 'iss_web_preview.js')).href);
mod.initSync({ module: fs.readFileSync(path.join(wasmDir, 'iss_web_preview_bg.wasm')) });
const fontsDir = path.join(site, 'public/fonts');
for (const f of ['Inter-Regular.otf', 'Inter-Medium.otf', 'Inter-SemiBold.otf', 'Inter-Bold.otf']) {
  mod.load_font(new Uint8Array(fs.readFileSync(path.join(fontsDir, f))));
}

const buildSpec = (page) => {
  const lines = [page.kind];
  if (page.frame) lines.push(`@frame ${page.frame}`);
  if (page.item) lines.push(`@item ${page.item}`);
  if (page.siblings) lines.push(`@siblings ${page.siblings}`);
  if (page.count) lines.push(`@count ${page.count}`);
  for (const p of page.presets) lines.push([p.label, p.classes, p.note].filter((x) => x !== undefined).join('\t'));
  return lines.join('\n');
};

let classStrings = 0;
let rendered = 0;
for (const [slug, page] of Object.entries(manifest.pages)) {
  const app = new mod.PreviewApp('util-preset', manifest.width, manifest.height, 1);
  try {
    const ok = app.set_preset_spec(buildSpec(page));
    if (!ok) fail(`${slug}: ${app.tw_diagnostic()}`);
    classStrings += page.presets.length + (page.frame ? 1 : 0) + (page.item ? 1 : 0) + (page.siblings ? 1 : 0);
    for (const look of [0, 1]) {
      app.set_look(look);
      app.render_frame();
      rendered += 1;
    }
  } finally {
    app.free();
  }
}
console.log(`wasm: ${classStrings} class strings parse with iss_core::parse_classes, ${rendered} stage renders without a trap`);

// ---- 3. built pages ------------------------------------------------------------------------
if (process.argv.includes('--built')) {
  const built = path.resolve(site, '../docs/utilities');
  let live = 0;
  let pills = 0;
  const statics = [];
  for (const p of pages) {
    const file = path.join(built, p.slug, 'index.html');
    if (!fs.existsSync(file)) fail(`missing built page ${file}`);
    const html = fs.readFileSync(file, 'utf8');
    if (html.includes('data-iss-live-host')) live += 1;
    else if ((html.match(/class="iss-studio-pill"/g) ?? []).length >= 2) pills += 1;
    else statics.push(p.slug);
  }
  if (statics.length) fail(`${statics.length} static utility pages without controls: ${statics.join(', ')}`);
  console.log(`built: ${live} live canvases + ${pills} pill-switcher pages = ${live + pills} / ${pages.length}, 0 static`);
}
console.log('PASS');
