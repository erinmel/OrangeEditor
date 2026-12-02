// Every guide page, in navigation order, grouped the way readers look for help
// (Diátaxis): learn by doing, get a task done, understand why, or look something up.
// A page's source is site/guides/<slug>.md when it exists, else site/pages/<slug>.html.
// Fields: slug, title, description, section, and an optional shorter navigation label.
export const sections = [
  ['start', 'Start here'],
  ['tutorials', 'Tutorials'],
  ['how-to', 'How-to guides'],
  ['concepts', 'Concepts'],
  ['reference', 'Reference'],
];

export const pages = [
  ['', 'Overview', 'A typed node graph foundation with a Rust host and egui editor.', 'start'],
  ['getting-started', 'Getting started', 'Open the desktop editor, run your first graph, and try the terminal runner.', 'start'],

  ['count-button-presses', 'Count button presses', 'Build a graph from an empty canvas: triggers, a variable, and actions that change it.', 'tutorials'],
  ['make-decisions', 'Make decisions with conditions', 'Build a thermostat that compares a value and follows one of two routes.', 'tutorials'],
  ['repeat-with-a-loop', 'Repeat an action with a loop', 'Raise a number to a power with Count, a variable and data wires.', 'tutorials'],
  ['read-json', 'Read values from JSON', 'Parse a JSON report, read nested fields with fallbacks, and act on them.', 'tutorials'],
  ['time-and-events', 'React to time and events', 'Send and hear events, wait without blocking, and run work on a timer.', 'tutorials'],
  ['automate-a-garden', 'Automate a garden', 'Combine a timer, JSON, a condition, a loop and counters in one automation.', 'tutorials'],
  ['run-a-graph-from-rust', 'Run a graph from Rust', 'Open a saved graph in your own program, press its buttons and read its variables.', 'tutorials'],

  ['editor', 'Use the editor', 'Place and wire typed nodes, configure variables and connections, and debug a flow.', 'how-to'],
  ['call-an-http-api', 'Call an HTTP API', 'Send a request through a connection and handle statuses, failures, and retries.', 'how-to'],
  ['mqtt', 'Send and receive MQTT messages', 'Subscribe to a sensor topic, decide on its readings, and publish commands.', 'how-to', 'MQTT messages'],
  ['react-to-file-changes', 'React to file changes', 'Watch a granted folder and act on what was created, changed, deleted, or renamed.', 'how-to'],
  ['share-between-graphs', 'Share values and events between graphs', 'Run several graphs at once and let them share variables and events.', 'how-to', 'Share between graphs'],
  ['custom-nodes', 'Make custom nodes', 'Extract graph functions, implement Wasm nodes, or register trusted Rust services.', 'how-to'],
  ['packages', 'Create packages', 'Export graph functions and pack, install, and update .orangeplug archives.', 'how-to'],
  ['embedding', 'Embed the runtime', 'Use orange-host to validate, execute, and observe graphs in a Rust application.', 'how-to'],
  ['game-loop', 'Run graphs in a game loop', 'Pump graphs from your frame loop and give them nodes that reach your own program.', 'how-to'],
  ['egui', 'Embed and customize the egui editor', 'Compose OrangeEditor panels, themes, icons, and text in your existing egui app.', 'how-to', 'Embed the editor'],

  ['data-and-execution', 'Data wires and execution wires', 'Why a graph has two kinds of wires, and when each one runs.', 'concepts', 'Data and execution'],
  ['security-model', 'Security model', 'What graphs and plugins may do, what stops them doing more, and what is up to you.', 'concepts'],
  ['types-and-conversions', 'Types and conversions', 'Why every value has an exact type, and why changing one is a visible node.', 'concepts'],

  ['troubleshooting', 'Troubleshooting', 'Find the symptom and follow the fix.', 'how-to'],
  ['nodes', 'Node reference', 'Find nodes by English, Spanish or Japanese name, stable ID, provider, or port.', 'reference', 'Nodes'],
  ['examples', 'Example graphs', 'Run real graphs and follow the nodes that make them work.', 'reference'],
  ['controls', 'Controls reference', 'Choose, style, and use the shared OrangeEditor egui controls.', 'reference', 'UI controls'],
  ['cli', 'Command-line reference', 'Every orange command and option, generated from the program itself.', 'reference', 'Command line'],
  ['glossary', 'Glossary', 'The words this documentation uses.', 'reference'],
  ['sdk', 'SDK reference', 'Rustdoc, Wasm guest bindings, the graph language, and versioned package contracts.', 'reference', 'SDK and API'],
];
