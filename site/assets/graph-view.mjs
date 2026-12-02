// Real example graphs drawn by the editor's own canvas (orange-docs-web). Each figure
// loads when it comes near the screen, follows the page's theme, and takes the pointer
// only after a click, so scrolling the page never turns into panning the graph.
const figures = [...document.querySelectorAll('figure[data-graph]')];
const spanish = document.documentElement.lang === 'es';
const dark = matchMedia('(prefers-color-scheme: dark)');
const text = spanish ? {
  loading: 'Cargando el grafo…',
  failed: 'El grafo interactivo no pudo arrancar. Activa WebGL o abre el ejemplo en el editor.',
} : {
  loading: 'Loading the graph…',
  failed: 'The interactive graph could not start. Enable WebGL, or open the example in the editor.',
};

// The site's theme picker: a saved choice on <html>, else the system's.
const appearance = () => document.documentElement.dataset.theme ?? (dark.matches ? 'dark' : 'light');

let module;
// The site builder writes this wasm-bindgen module into the published asset directory.
//noinspection JSFileReferences
const load = () => module ??= import('./live/orange_docs_web.js').then(async loaded => {
  await loaded.default();
  return loaded;
});

const views = new Set();
const follow = () => { for (const view of views) view.set_appearance(appearance()); };
new MutationObserver(follow).observe(document.documentElement, {attributeFilter: ['data-theme']});
dark.addEventListener('change', follow);

// The graph with only the named nodes and the wires between them.
function only(graph, keep) {
  if (!keep.length) return graph;
  const nodes = graph.nodes.filter(node => keep.includes(node.name));
  const ids = new Set(nodes.map(node => node.id));
  const edges = (graph.edges ?? []).filter(edge => ids.has(edge.from.node) && ids.has(edge.to.node));
  return {...graph, nodes, edges};
}

async function start(figure) {
  const frame = figure.querySelector('.graph-view');
  const canvas = frame.querySelector('canvas');
  const status = figure.querySelector('.graph-view-status');
  status.textContent = text.loading;
  try {
    const [{GraphView}, response] = await Promise.all([load(), fetch(figure.dataset.graph)]);
    if (!response.ok) throw new Error(response.statusText);
    const keep = figure.dataset.keep ? figure.dataset.keep.split('|') : [];
    const example = await response.json();
    const graph = figure.dataset.empty ? {...example, nodes: [], edges: []} : only(example, keep);
    const select = figure.dataset.select && graph.nodes.find(node => node.name === figure.dataset.select)?.id;
    const view = await GraphView.start(canvas, JSON.stringify(graph), document.documentElement.lang,
      appearance(), select || undefined, figure.dataset.panel || undefined);
    views.add(view);
    frame.dataset.state = 'ready';
    status.textContent = '';

    const explore = figure.querySelector('.graph-view-explore');
    const reset = figure.querySelector('.graph-view-reset');
    explore.hidden = false;
    reset.hidden = false;
    const engage = on => {
      frame.dataset.engaged = String(on);
      explore.setAttribute('aria-pressed', String(on));
      if (on) canvas.focus();
    };
    explore.addEventListener('click', () => engage(frame.dataset.engaged !== 'true'));
    frame.addEventListener('keydown', event => {
      if (event.key === 'Escape') engage(false);
    });
    document.addEventListener('pointerdown', event => {
      if (!figure.contains(event.target)) engage(false);
    });
    reset.addEventListener('click', () => view.reset());
    window.addEventListener('pagehide', event => {
      if (!event.persisted) view.stop();
    });
  } catch {
    frame.dataset.state = 'failed';
    status.textContent = text.failed;
  }
}

const nearby = new IntersectionObserver(entries => {
  for (const entry of entries) {
    if (!entry.isIntersecting) continue;
    nearby.unobserve(entry.target);
    start(entry.target);
  }
}, {rootMargin: '400px 0px'});
for (const figure of figures) nearby.observe(figure);
