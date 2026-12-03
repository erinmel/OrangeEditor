#!/usr/bin/env node
// Writes the licenses the desktop application shows in Settings → Licenses:
// OrangeEditor's own license and the license of every third-party crate compiled into
// orange-desktop on its release platforms (about.toml), grouped by identical text.
// The file is built into the program, so every package, including the bare Windows
// .exe, carries the notices its dependencies' licenses ask for.
//
// With --check it fails when the recorded file differs from a fresh generation, so a
// dependency change cannot ship stale notices. Needs cargo-about (ABOUT_VERSION below,
// CARGO_ABOUT_VERSION in .github/workflows/checks.yml).
import process from 'node:process';
import {spawnSync} from 'node:child_process';
import {readFileSync, writeFileSync, existsSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

const ABOUT_VERSION = '0.9.3';
const root = fileURLToPath(new URL('../', import.meta.url));
const output = join(root, 'app', 'crates', 'apps', 'orange-desktop', 'licenses', 'licenses.json');
const help = 'Usage: node tools/licenses.mjs [--check]';

// License texts that cargo-about can only fill from a generic template, replaced by the
// real notice recorded in the repository: crate@version → SPDX id → file.
const OVERRIDES = {
  'egui-lucide@0.2.0': {
    // The Lucide icon artwork the crate draws.
    ISC: 'app/crates/apps/orange-editor-ui/licenses/egui-lucide-0.2.0-artwork.txt',
  },
};

const options = process.argv.slice(2);
if (options.includes('--help')) {
  console.log(help);
  process.exit(0);
}
const check = options.includes('--check');
const unknown = options.filter(option => option !== '--check');
if (unknown.length > 0) {
  console.error(`Unknown option ${unknown[0]}. ${help}`);
  process.exit(2);
}

function run(command, args) {
  const result = spawnSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (result.error) {
    console.error(`${command}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
  return result.stdout;
}

/** Line endings and trailing spaces vary between crates; the words do not. */
export function normalize(text) {
  return text.replace(/\r\n?/g, '\n').split('\n').map(line => line.trimEnd()).join('\n').trim();
}

function read(path) {
  return normalize(readFileSync(join(root, path), 'utf8'));
}

/** Turns cargo-about's JSON report into the compact, stable form the program embeds. */
export function compact(report, own) {
  const groups = new Map();
  for (const license of report.licenses) {
    for (const use of license.used_by) {
      const crate = use.crate;
      const replacement = OVERRIDES[`${crate.name}@${crate.version}`]?.[license.id];
      const text = replacement ? read(replacement) : normalize(license.text);
      const key = `${license.id}\n${text}`;
      if (!groups.has(key)) groups.set(key, {id: license.id, name: license.name, text, packages: new Map()});
      groups.get(key).packages.set(`${crate.name}@${crate.version}`, {
        name: crate.name,
        version: crate.version,
        authors: (crate.authors ?? []).join(', '),
        source: crate.repository || crate.homepage || `https://crates.io/crates/${crate.name}`,
      });
    }
  }
  const byPackage = (a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en');
  const third_party = [...groups.values()]
    .map(group => ({...group, packages: [...group.packages.values()].sort(byPackage)}))
    .sort((a, b) => a.id.localeCompare(b.id, 'en') || byPackage(a.packages[0], b.packages[0]));
  return {
    generator: `cargo-about ${ABOUT_VERSION} through tools/licenses.mjs; do not edit by hand`,
    ...own,
    third_party,
  };
}

function ownLicense() {
  const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  const expression = manifest.match(/^license\s*=\s*"([^"]+)"/m)?.[1];
  if (!expression) throw new Error('The workspace Cargo.toml has no license field.');
  return {
    product: 'OrangeEditor',
    expression,
    own: [
      {id: 'MIT', name: 'MIT License', text: read('LICENSE-MIT')},
      {id: 'Apache-2.0', name: 'Apache License 2.0', text: read('LICENSE-APACHE')},
    ],
  };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const version = run('cargo', ['about', '--version']).trim();
  if (version !== `cargo-about ${ABOUT_VERSION}`) {
    console.error(`Found ${version || 'no cargo-about'}; install the pinned one with
  cargo install --locked cargo-about --version ${ABOUT_VERSION} --features cli`);
    process.exit(1);
  }
  const report = JSON.parse(run('cargo', ['about', 'generate', '--format', 'json', '--locked',
    '-m', 'app/crates/apps/orange-desktop/Cargo.toml', '-c', 'about.toml']));
  const fresh = `${JSON.stringify(compact(report, ownLicense()), null, 1)}\n`;
  if (!check) {
    writeFileSync(output, fresh);
    console.log('recorded app/crates/apps/orange-desktop/licenses/licenses.json');
  } else if (existsSync(output) && readFileSync(output, 'utf8') === fresh) {
    console.log('licenses.json is current');
  } else {
    console.error(`app/crates/apps/orange-desktop/licenses/licenses.json is out of date with Cargo.lock.
Run node tools/licenses.mjs and commit the file.`);
    process.exit(1);
  }
}
