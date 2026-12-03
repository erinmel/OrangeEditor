import test from 'node:test';
import assert from 'node:assert/strict';
import {compact, normalize} from './licenses.mjs';

const crate = (name, version, extra = {}) => ({name, version, authors: [], repository: null, homepage: null, ...extra});
const own = {product: 'OrangeEditor', expression: 'MIT OR Apache-2.0', own: []};

test('texts that differ only in line endings and trailing spaces are one group', () => {
  assert.equal(normalize('MIT License\r\n\r\nCopyright  \r\n'), 'MIT License\n\nCopyright');
  const report = {licenses: [
    {id: 'MIT', name: 'MIT License', text: 'Permission\r\n', used_by: [{crate: crate('zeta', '1.0.0')}]},
    {id: 'MIT', name: 'MIT License', text: 'Permission  \n', used_by: [{crate: crate('alpha', '2.0.0')}]},
  ]};
  const {third_party} = compact(report, own);
  assert.equal(third_party.length, 1);
  assert.deepEqual(third_party[0].packages.map(p => p.name), ['alpha', 'zeta']);
});

test('groups sort by license then first package, and every package has a source', () => {
  const report = {licenses: [
    {id: 'MIT', name: 'MIT License', text: 'b', used_by: [{crate: crate('b', '1.0.0', {homepage: 'https://b.example'})}]},
    {id: 'Apache-2.0', name: 'Apache License 2.0', text: 'a', used_by: [{crate: crate('a', '1.0.0', {repository: 'https://git.example/a', authors: ['Ann', 'Bo']})}]},
    {id: 'MIT', name: 'MIT License', text: 'c', used_by: [{crate: crate('a', '1.0.0')}]},
  ]};
  const {third_party} = compact(report, own);
  assert.deepEqual(third_party.map(g => `${g.id}:${g.packages[0].name}`), ['Apache-2.0:a', 'MIT:a', 'MIT:b']);
  assert.deepEqual(third_party[0].packages[0], {name: 'a', version: '1.0.0', authors: 'Ann, Bo', source: 'https://git.example/a'});
  assert.equal(third_party[1].packages[0].source, 'https://crates.io/crates/a');
  assert.equal(third_party[2].packages[0].source, 'https://b.example');
});

test('a recorded notice replaces a generic template for that crate only', () => {
  const template = 'ISC License\n\nCopyright <year> <owner>';
  const report = {licenses: [{id: 'ISC', name: 'ISC License', text: template, used_by: [
    {crate: crate('egui-lucide', '0.2.0')},
    {crate: crate('other', '1.0.0')},
  ]}]};
  const {third_party} = compact(report, own);
  const lucide = third_party.find(g => g.packages.some(p => p.name === 'egui-lucide'));
  assert.match(lucide.text, /Lucide Icons and Contributors/);
  assert.equal(third_party.find(g => g.packages.some(p => p.name === 'other')).text, template);
});
