#!/usr/bin/env node
// Compares the public Rust API of the supported embedding crates (docs/02, "Embedding
// surface") with the copy recorded in app/api, so every change to it shows in review.
// With --bless it records the current API instead.
//
// Rustdoc's JSON output is unstable, so it is built with the pinned stable toolchain and
// RUSTC_BOOTSTRAP=1, in its own target folder so the main build keeps its cache.
// Needs cargo-public-api (see PUBLIC_API_VERSION in .github/workflows/checks.yml).
import process from 'node:process';
import {spawnSync} from 'node:child_process';
import {mkdirSync, readFileSync, writeFileSync, existsSync} from 'node:fs';
import {join, relative} from 'node:path';
import {fileURLToPath} from 'node:url';

const CRATES = ['orange-host', 'orange-sdk', 'orange-editor-ui'];
const help = 'Usage: node tools/public-api.mjs [--bless]';

const options = process.argv.slice(2);
if (options.includes('--help')) {
  console.log(help);
  process.exit(0);
}
const bless = options.includes('--bless');
const unknown = options.filter(option => option !== '--bless');
if (unknown.length > 0) {
  console.error(`Unknown option ${unknown[0]}. ${help}`);
  process.exit(2);
}

const root = fileURLToPath(new URL('../', import.meta.url));
const target = join(root, 'target', 'public-api');
const recorded = join(root, 'app', 'api');
mkdirSync(recorded, {recursive: true});

function run(command, args, env = {}) {
  const result = spawnSync(command, args, {
    cwd: root,
    env: {...process.env, ...env},
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (result.error) {
    console.error(`${command}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
  return result.stdout;
}

const changed = [];
for (const crate of CRATES) {
  run('cargo', ['rustdoc', '--locked', '-q', '-p', crate, '--lib', '--target-dir', target,
    '--', '-Z', 'unstable-options', '--output-format', 'json'], {RUSTC_BOOTSTRAP: '1'});
  const json = join(target, 'doc', `${crate.replaceAll('-', '_')}.json`);
  // Blanket and auto-trait impls are left out: they change with dependencies, not with us.
  const api = run('cargo', ['public-api', '--rustdoc-json', json, '-ss', '--color', 'never']);
  const file = join(recorded, `${crate}.txt`);
  if (bless) {
    writeFileSync(file, api);
    console.log(`recorded ${crate} in app/api/${crate}.txt`);
    continue;
  }
  const before = existsSync(file) ? readFileSync(file, 'utf8') : '';
  if (before === api) {
    console.log(`${crate}: public API unchanged`);
    continue;
  }
  changed.push(crate);
  const fresh = join(target, `${crate}.txt`);
  writeFileSync(fresh, api);
  spawnSync('git', ['--no-pager', 'diff', '--no-index', '--', relative(root, file), relative(root, fresh)],
    {cwd: root, stdio: 'inherit'});
}

if (changed.length > 0) {
  console.error(`\nThe public API of ${changed.join(', ')} changed (diff above). If that is intended, run
  node tools/public-api.mjs --bless
and commit app/api. A breaking change needs a migration note in CHANGELOG.md.`);
  process.exit(1);
}
