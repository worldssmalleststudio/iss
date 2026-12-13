#!/usr/bin/env node
/**
 * Checks every Tailwind class string shown on the landing page against the real ISS parser.
 *
 * Sources:
 *   - every tw!("...") literal in src/data/snippets.ts (the "Peek Rust" panes)
 *   - every data-tw="..." attribute in src/components/site/*.astro (class chips on the page)
 *
 * It builds a throwaway binary in the OS temp folder that path-depends on crates/iss-core
 * (zero dependencies, so the build is quick) and feeds it one class string per line.
 *
 * Usage: node scripts/verify-landing-snippets.mjs [--list]
 */

import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const site = path.resolve(here, '..');
const repo = path.resolve(site, '..');

function collect() {
  const out = new Map();
  const snippetSrc = fs.readFileSync(path.join(site, 'src/data/snippets.ts'), 'utf8');
  for (const m of snippetSrc.matchAll(/tw!\(\s*"([^"]+)"\s*\)/g)) out.set(m[1], 'snippets.ts');

  const dir = path.join(site, 'src/components/site');
  for (const f of fs.readdirSync(dir)) {
    if (!f.endsWith('.astro')) continue;
    const src = fs.readFileSync(path.join(dir, f), 'utf8');
    for (const m of src.matchAll(/data-tw="([^"]+)"/g)) out.set(m[1], f);
  }
  return out;
}

const classes = collect();
if (process.argv.includes('--list')) {
  for (const [c, src] of classes) console.log(`${src}\t${c}`);
  process.exit(0);
}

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
    let mut bad = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let s = line.trim();
        if s.is_empty() { continue; }
        if let Err(e) = iss_core::parse_classes(s) {
            bad += 1;
            println!("FAIL {s}\\n     {e}");
        }
    }
    std::process::exit(if bad > 0 { 1 } else { 0 });
}
`,
);

execFileSync('cargo', ['build', '-q', '-j', '2'], {
  cwd: work,
  stdio: 'inherit',
  env: { ...process.env, CARGO_TARGET_DIR: path.join(work, 'target') },
});

const bin = path.join(work, 'target/debug/iss-landing-twcheck');
const run = spawnSync(bin, [], { input: [...classes.keys()].join('\n'), encoding: 'utf8' });
process.stdout.write(run.stdout);
if (run.status !== 0) {
  console.error(`Landing class check failed (${classes.size} strings checked).`);
  process.exit(1);
}
console.log(`PASS: ${classes.size} landing class strings parse with iss_core::parse_classes.`);
