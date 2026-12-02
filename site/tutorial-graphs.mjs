// What each <!-- tutorial-graph: <name> [<example>] --> marker opens in the browser
// viewer: the example graph, optionally only some of its nodes (by name), a card to
// select so Properties shows it, and an editor tab to show beside the canvas. `empty`
// shows the graph's declarations with no nodes yet, as a tutorial's first step does.
// `tall` gives a larger graph more height, so its cards stay readable beside a panel.
export const tutorialGraphs = {
  'counter-variable': {empty: true, panel: 'variables'},
  'counter-trigger': {keep: ['Increment'], select: 'Increment'},
  'counter-decrement': {keep: ['Increment', 'Add one', 'Decrement', 'Subtract one']},
  'counter-first-step': {keep: ['Increment', 'Add one']},
  'editor-counter-properties': {select: 'Add one'},
  'editor-counter-variables': {panel: 'variables'},
  'power-loop-start': {keep: ['Calculate power', 'Reset accumulator to 1', 'Count exponent iterations', 'Exponent']},
  'editor-http-connections': {panel: 'connections'},
  'thermostat-buttons': {keep: ['Warmer', 'Add a degree', 'Colder', 'Take a degree'], panel: 'variables'},
  'thermostat-condition': {keep: ['Warmer', 'Add a degree', 'Colder', 'Take a degree', 'Read temperature', 'Below 19?', 'Too cold?'], select: 'Too cold?'},
  'thermostat-with-branch': {panel: 'variables'},
  'weather-parse': {keep: ['Read the report', 'Report text', 'Parse JSON', 'City name', 'Keep the city'], select: 'City name'},
  'weather-from-json': {panel: 'variables', tall: true},
  'watchdog-event': {keep: ['Heartbeat', 'Send heartbeat', 'Restart countdown', 'Clear idle'], panel: 'variables'},
  'idle-watchdog': {panel: 'variables'},
  'garden-sensor': {keep: ['Soil dries out', 'Report dry soil', 'Rain falls', 'Report wet soil'], panel: 'variables'},
  'garden-timer': {keep: ['Soil dries out', 'Report dry soil', 'Rain falls', 'Report wet soil', 'Every second', 'Sensor JSON', 'Parse reading', 'Moisture level', 'Keep moisture'], panel: 'variables'},
  'garden-decision': {keep: ['Soil dries out', 'Report dry soil', 'Rain falls', 'Report wet soil', 'Every second', 'Sensor JSON', 'Parse reading', 'Moisture level', 'Keep moisture', 'Below 30?', 'Too dry?', 'Pump on', 'Pump stays off'], panel: 'variables', tall: true},
  'plant-watering': {panel: 'variables', tall: true},
  'mqtt-garden': {panel: 'connections'},
  'editor-file-trigger': {panel: 'connections', select: 'On file change'},
};
