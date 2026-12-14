#!/usr/bin/env bun
/**
 * Checks the class strings on the home page against the real ISS parser.
 *
 *   - every class string in src/data/landing.ts parses with iss_core::parse_classes,
 *     including every combination the utility explorer can build
 *   - every class has a CSS mapping in src/lib/tw-preview.ts, so no preview silently ignores one
 *   - each typo on the page fails with exactly the message shown in the terminal pane
 *
 * It builds a throwaway binary in the OS temp folder that path-depends on crates/iss-core
 * (no other dependencies, so the build is quick) and feeds it one class string per line.
 *
 * Usage: bun scripts/verify-landing-snippets.mjs [--list]
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { allClassStrings, typos, typoBase } from '../src/data/landing.ts';
import { supports } from '../src/lib/tw-preview.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');

const classes = allClassStrings();
if (process.argv.includes('--list')) {
  for (const [c, src] of classes) console.log(`${src}\t${c}`);
  process.exit(0);
}

const failures = [];

// 1. Preview mapping for every class token.
const tokens = new Set();
for (const s of classes.keys()) for (const t of s.split(/\s+/).filter(Boolean)) tokens.add(t);
for (const t of tokens) if (!supports(t)) failures.push(`no preview mapping in tw-preview.ts for '${t}'`);

// 2. Real parser.
const work = path.join(os.tmpdir(), 'iss-landing-twcheck');
fs.mkdirSync(path.join(work, 'src'), { recursive: true });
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

const typoInputs = typos.map((t) => typoBase.replace(t.good, t.bad));
const inputs = [...classes.keys(), ...typoInputs];
const run = spawnSync('nice', ['-n', '19', 'cargo', 'run', '--quiet', '--release'], {
  cwd: work,
  input: inputs.join('\n') + '\n',
  encoding: 'utf8',
  env: { ...process.env, CARGO_BUILD_JOBS: '2' },
  maxBuffer: 16 * 1024 * 1024,
});
if (run.status !== 0) {
  console.error(run.stderr);
  console.error('FAIL: could not build or run the iss_core checker');
  process.exit(1);
}
const lines = run.stdout.trim().split('\n');
const sources = [...classes.values()];
inputs.forEach((input, i) => {
  const out = lines[i] ?? '';
  if (i < classes.size) {
    if (out !== 'OK') failures.push(`${sources[i]}: "${input}"\n    ${out}`);
  } else {
    const typo = typos[i - classes.size];
    const want = `ERR ${typo.message}`;
    if (out !== want) failures.push(`typo ${typo.id}: expected\n    ${want}\n  got\n    ${out}`);
  }
});

if (failures.length) {
  for (const f of failures) console.error(`FAIL: ${f}`);
  process.exit(1);
}
console.log(
  `PASS: ${classes.size} landing class strings parse with iss_core::parse_classes, ${tokens.size} classes have previews, ${typos.length} typo messages match.`,
);
