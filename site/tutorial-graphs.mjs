// What each <!-- tutorial-graph: <name> [<example>] --> marker opens in the browser
// viewer: the example graph, optionally only some of its nodes (by name), a card to
// select so Properties shows it, and an editor tab to show beside the canvas.
export const tutorialGraphs = {
  'counter-first-step': {keep: ['Increment', 'Add one']},
  'editor-counter-properties': {select: 'Add one'},
  'editor-counter-variables': {panel: 'variables'},
  'power-loop-start': {keep: ['Calculate power', 'Reset accumulator to 1', 'Count exponent iterations', 'Exponent']},
  'editor-http-connections': {panel: 'connections'},
  'editor-file-trigger': {panel: 'connections', select: 'On file change'},
};
