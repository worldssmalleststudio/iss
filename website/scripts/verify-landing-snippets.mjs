#!/usr/bin/env bun
/**
 * Checks the home page against the real ISS crates.
 *
 *   1. src/lib/tw-colors.ts matches crates/iss-core/src/palette.rs exactly
 *   2. every class string in src/data/landing.ts parses with iss_core::parse_classes and every
 *      class in it has a preview mapping in src/lib/tw-preview.ts
 *   3. every sample the sandbox grammar accepts (grammarSamples) parses with iss_core
 *   4. every typed builder call the sandbox can show (typed-builder.ts) compiles against iss_core
 *   5. each typo preset fails with exactly the message the page prints
 *   6. the TypeScript port of iss_core's typo hints (iss-suggest.ts) agrees with iss_core on a
 *      set of probe tokens
 *
 * It builds a throwaway crate in the OS temp folder that path-depends on crates/iss-core
 * (no other dependencies, so the build is quick).
 *
 * Usage: bun scripts/verify-landing-snippets.mjs [--list]
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { allClassStrings, presets, sandboxStart } from '../src/data/landing.ts';
import { supports, grammarSamples } from '../src/lib/tw-preview.ts';
import { PALETTE } from '../src/lib/tw-colors.ts';
import { typedToken, typedChain } from '../src/lib/typed-builder.ts';
import { suggestClassFix, unknownDiagnostic } from '../src/lib/iss-suggest.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');

const classes = allClassStrings();
if (process.argv.includes('--list')) {
  for (const [c, src] of classes) console.log(`${src}\t${c}`);
  process.exit(0);
}

const failures = [];

// 1. Palette table.
const paletteRs = fs.readFileSync(path.join(repo, 'crates/iss-core/src/palette.rs'), 'utf8');
let paletteCount = 0;
for (const [, fam, shade, hex] of paletteRs.matchAll(/\b([A-Z]+)_(\d+) = 0x([0-9a-fA-F]{6})/g)) {
  paletteCount++;
  const want = `#${hex.toLowerCase()}`;
  const got = PALETTE[fam.toLowerCase()]?.[shade];
  if (got !== want) failures.push(`tw-colors.ts ${fam.toLowerCase()}-${shade} is ${got}, palette.rs has ${want}`);
}

// 2. Preview mapping for every class on the page.
const tokens = new Set();
for (const s of classes.keys()) for (const t of s.split(/\s+/).filter(Boolean)) tokens.add(t);
for (const t of tokens) if (!supports(t)) failures.push(`no preview mapping in tw-preview.ts for '${t}'`);

// 3 and 4. Grammar samples, and a typed call for each.
const samples = grammarSamples();
for (const s of samples) if (!supports(s)) failures.push(`grammar sample '${s}' has no preview mapping`);
const typedLines = [];
for (const s of samples) {
  const call = typedToken(s);
  if (!call) failures.push(`no typed builder call for grammar sample '${s}'`);
  else typedLines.push(`    let _ = IssStyle::new()${call}; // ${s}`);
}
for (const s of [...classes.keys(), sandboxStart]) {
  const chain = typedChain(s, '        ');
  if (chain.includes('//')) failures.push(`typed chain for "${s}" has an unmapped class`);
  else typedLines.push(`    let _ = ${chain};`);
}

// 6. Probe tokens for the typo hint port: typos, near misses and valid classes.
const probes = [
  'roundd-xl', 'rounded-xll', 'bg-znc-900', 'bg-zync-900/50', 'text-slte-500', 'border-zinc-1000', 'bg-blu-500',
  'shadw-lg', 'shadow-xxl', 'blur-mega', 'backdrop-blru-md', 'hovr:scale-105', 'drak:bg-zinc-900', 'focus-visble:ring-2',
  'flex-grow', 'flex-shrink-0', 'bg-opacity-50', 'text-opacity-25', 'overflow-ellipsis', 'itmes-center', 'justfy-between',
  'opactiy-50', 'font-semibld', 'text-centre', 'p-6x', 'roundedxl', 'gird', 'flx', 'w-ful', 'uppercse',
  'rounded-3xl', 'p-6', 'bg-white/75', 'backdrop-blur-xl', 'shadow-xl', 'scale-105', 'rotate-2', 'hover:bg-zinc-800',
  'bg-(--color-card)/80', 'text-(--color-ink)', 'border-4', 'rounded-4xl',
];

// The Rust side: one bin parses stdin, one only has to compile.
const work = path.join(os.tmpdir(), 'iss-landing-twcheck');
fs.mkdirSync(path.join(work, 'src/bin'), { recursive: true });
fs.writeFileSync(
  path.join(work, 'Cargo.toml'),
  `[package]
name = "iss-landing-twcheck"
version = "0.1.0"
edition = "2021"

[dependencies]
iss-core = { path = ${JSON.stringify(path.join(repo, 'crates/iss-core'))} }

[workspace]
`,
);
fs.writeFileSync(
  path.join(work, 'src/main.rs'),
  `use std::io::BufRead;
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match iss_core::parse_classes(line.trim()) {
            Ok(_) => println!("OK"),
            Err(e) => println!("ERR {}", e.diagnostic()),
        }
    }
}
`,
);
fs.writeFileSync(
  path.join(work, 'src/bin/typed.rs'),
  `#![allow(unused)]
use iss_core::{palette, IssColor, IssStyle};
fn main() {
${typedLines.join('\n')}
}
`,
);

const cargo = (args, input) =>
  spawnSync('nice', ['-n', '19', 'cargo', ...args], {
    cwd: work,
    input,
    encoding: 'utf8',
    env: { ...process.env, CARGO_BUILD_JOBS: '2' },
    maxBuffer: 64 * 1024 * 1024,
  });

// ISS_TWCHECK_BIN=<path> reuses an iss-landing-twcheck binary built earlier from the same
// crates/iss-core, so the parse checks run without cargo. The typed builder compile check
// needs cargo and is skipped in that mode.
const prebuilt = process.env.ISS_TWCHECK_BIN;
if (prebuilt && !fs.existsSync(prebuilt)) {
  console.error(`FAIL: ISS_TWCHECK_BIN does not exist: ${prebuilt}`);
  process.exit(1);
}
const build = prebuilt ? { status: 0 } : cargo(['build', '--quiet', '--release', '--bins']);
if (build.status !== 0) {
  const errs = (build.stderr.match(/^error(\[E\d+\])?: .*$/gm) ?? []).slice(0, 40);
  const where = (build.stderr.match(/^\s+--> src\/bin\/typed\.rs:\d+.*$/gm) ?? []).slice(0, 40);
  const lines = fs.readFileSync(path.join(work, 'src/bin/typed.rs'), 'utf8').split('\n');
  for (const w of where) {
    const n = Number(w.match(/typed\.rs:(\d+)/)[1]);
    failures.push(`typed builder call does not compile: ${lines[n - 1]?.trim()}`);
  }
  if (!where.length) {
    console.error(build.stderr);
    console.error('FAIL: could not build the iss_core checker');
    process.exit(1);
  }
  for (const e of errs.slice(0, 5)) console.error(e);
} else {
  const presetInputs = presets.filter((p) => p.message).map((p) => p.tw);
  const inputs = [...classes.keys(), ...samples, ...presetInputs, ...probes];
  const input = inputs.join('\n') + '\n';
  const run = prebuilt
    ? spawnSync(prebuilt, [], { input, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
    : cargo(['run', '--quiet', '--release', '--bin', 'iss-landing-twcheck'], input);
  if (run.status !== 0) {
    console.error(run.stderr);
    console.error('FAIL: could not run the iss_core checker');
    process.exit(1);
  }
  const out = run.stdout.trim().split('\n');
  let i = 0;
  for (const [s, src] of classes) {
    if (out[i] !== 'OK') failures.push(`${src}: "${s}"\n    ${out[i]}`);
    i++;
  }
  for (const s of samples) {
    if (out[i] !== 'OK') failures.push(`grammar sample '${s}' does not parse:\n    ${out[i]}`);
    i++;
  }
  for (const p of presets.filter((x) => x.message)) {
    const want = `ERR ${p.message}`;
    if (out[i] !== want) failures.push(`preset ${p.tw}: page says\n    ${want}\n  iss_core says\n    ${out[i]}`);
    i++;
  }
  for (const t of probes) {
    const rust = out[i++];
    const jsKnows = supports(t);
    const hint = suggestClassFix(t);
    if (jsKnows && rust !== 'OK') failures.push(`probe '${t}': the sandbox accepts it, iss_core says ${rust}`);
    if (!jsKnows && hint && rust !== `ERR ${unknownDiagnostic(t)}`)
      failures.push(`probe '${t}': the sandbox says\n    ERR ${unknownDiagnostic(t)}\n  iss_core says\n    ${rust}`);
    if (rust.startsWith("ERR tw! error: unknown Tailwind class") && rust !== `ERR ${unknownDiagnostic(t)}`)
      failures.push(`probe '${t}': hint port differs:\n    port:     ERR ${unknownDiagnostic(t)}\n    iss_core: ${rust}`);
  }
}

if (failures.length) {
  for (const f of failures) console.error(`FAIL: ${f}`);
  process.exit(1);
}
console.log(
  `PASS: ${paletteCount} palette colors match, ${classes.size} page class strings and ${samples.length} grammar samples parse with iss_core, ${typedLines.length} typed builder calls ${prebuilt ? 'map (compile check skipped: no cargo)' : 'compile'}, ${presets.filter((p) => p.message).length} typo messages and ${probes.length} probe tokens match the hint port.`,
);
