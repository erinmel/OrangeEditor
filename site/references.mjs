import {execFileSync} from 'node:child_process';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import {basename, dirname, join} from 'node:path';

// Source filenames and public routes. Rustdoc supplies the titles and headings.
export const references = [
  ['11-graph-language.md', 'graph-language', 'Types, execution, functions and graph semantics.'],
  ['12-graph-data-structures.md', 'graph-file-format', 'The versioned graph document and value formats.'],
  ['04-expansion-plugins.md', 'packages', 'Manifests, providers, permissions and package lifecycle.'],
  ['13-internationalization.md', 'internationalization', 'Fluent catalogues, namespaced text and locale fallback.'],
];

/// Renders one Markdown file with the pinned toolchain's rustdoc, without its title:
/// the page supplies its own heading. Links stay as written.
// <!-- snippet: <path> <region> --> becomes a Rust code block holding the lines between
// `// docs:start <region>` and `// docs:end <region>` of that file, so guides quote code
// that CI compiles and runs instead of a copy that can drift.
async function expandSnippets(root, text, file) {
  const sources = new Map();
  let expanded = text;
  for (const [marker, path, region] of text.matchAll(/<!-- snippet: (\S+) ([a-z0-9-]+) -->/g)) {
    if (!sources.has(path)) sources.set(path, (await readFile(join(root, path), 'utf8')).split('\n'));
    const lines = sources.get(path);
    const start = lines.findIndex(line => line.trim() === '// docs:start ' + region);
    const end = lines.findIndex((line, index) => index > start && line.trim() === '// docs:end ' + region);
    if (start < 0 || end < 0) throw new Error('No snippet region ' + region + ' in ' + path + ' for ' + file);
    const body = lines.slice(start + 1, end).filter(line => !/^\s*\/\/ docs:(start|end) /.test(line));
    const indent = Math.min(...body.filter(line => line.trim()).map(line => line.match(/^ */)[0].length));
    expanded = expanded.replace(marker, '```rust\n' + body.map(line => line.slice(indent)).join('\n') + '\n```');
  }
  return expanded;
}

export async function renderMarkdown(root, target, file) {
  const output = join(target, 'orange-docs-markdown', 'guides');
  await mkdir(output, {recursive: true});
  const text = await readFile(file, 'utf8');
  if (text.includes('<!-- snippet: ')) {
    const expanded = join(target, 'orange-docs-markdown', 'expanded', basename(dirname(file)));
    await mkdir(expanded, {recursive: true});
    file = join(expanded, basename(file));
    await writeFile(file, await expandSnippets(root, text, file));
  }
  execFileSync('rustdoc', ['--edition', '2024', '--markdown-no-toc', '--output', output, file],
    {cwd: root, stdio: 'inherit'});
  const html = await readFile(join(output, basename(file).replace(/\.md$/, '.html')), 'utf8');
  const article = html.match(/<h1 class="title">[^<]+<\/h1>([\s\S]+)<\/body>/);
  if (!article) throw new Error('Could not read the Rustdoc Markdown output for ' + file);
  return article[1].replace(/<a class="doc-anchor" href="#[^"]+">[^<]*<\/a>/g, '');
}

export async function loadReferences(root, target, source, tree) {
  const output = join(target, 'orange-docs-markdown');
  await mkdir(output, {recursive: true});
  const rendered = new Map();
  for (const [file, slug, description] of references) {
    execFileSync('rustdoc', ['--edition', '2024', '--markdown-no-toc', '--output', output, 'docs/' + file],
      {cwd: root, stdio: 'inherit'});
    const html = await readFile(join(output, file.replace(/\.md$/, '.html')), 'utf8');
    const article = html.match(/<h1 class="title">([^<]+)<\/h1>([\s\S]+)<\/body>/);
    if (!article) throw new Error('Could not read the Rustdoc Markdown output for ' + file);
    const [, title, section] = article;
    const body = section.replace(/<a class="doc-anchor" href="#[^"]+">[^<]*<\/a>/g, '');
    const ids = new Set([...body.matchAll(/\sid="([^"]+)"/g)].map(([, id]) => id));
    rendered.set('docs/' + file, {file, slug, title, description, body, ids});
  }

  return [...rendered.values()].map(({file, slug, title, description, body}) => ({
    file, slug, title, description,
    body: '<p><a href="' + source + 'docs/' + file + '">View Markdown source</a></p>' +
      body.replace(/\bhref="([^"]+)"/g, (attribute, href) => {
        if (href.startsWith('#') || /^(?:[a-z][a-z\d+.-]*:|\/)/i.test(href)) return attribute;
        const resolved = new URL(href, 'https://repo.invalid/docs/' + file);
        const path = resolved.pathname.slice(1);
        const linked = rendered.get(path);
        if (linked && (!resolved.hash || linked.ids.has(decodeURIComponent(resolved.hash.slice(1))))) {
          return 'href="../' + linked.slug + '/' + resolved.hash + '"';
        }
        const base = path.endsWith('/') || !path.split('/').at(-1).includes('.') ? tree : source;
        return 'href="' + base + path + resolved.search + resolved.hash + '"';
      }),
  }));
}
