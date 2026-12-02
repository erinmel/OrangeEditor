// What each <!-- tutorial-graph: <name> [<example>] --> marker opens in the browser
// viewer: the example graph, optionally only some of its nodes (by name), a card to
// select so Properties shows it, and an editor tab to show beside the canvas. `empty`
// shows the graph's declarations with no nodes yet, as a tutorial's first step does.
export const tutorialGraphs = {
  'counter-variable': {empty: true, panel: 'variables'},
  'counter-trigger': {keep: ['Increment'], select: 'Increment'},
  'counter-decrement': {keep: ['Increment', 'Add one', 'Decrement', 'Subtract one']},
  'counter-first-step': {keep: ['Increment', 'Add one']},
  'editor-counter-properties': {select: 'Add one'},
  'editor-counter-variables': {panel: 'variables'},
  'power-loop-start': {keep: ['Calculate power', 'Reset accumulator to 1', 'Count exponent iterations', 'Exponent']},
  'editor-http-connections': {panel: 'connections'},
  'editor-file-trigger': {panel: 'connections', select: 'On file change'},
};
