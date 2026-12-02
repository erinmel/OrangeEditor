# Run graphs in a game loop

A game, a simulation or a 3D tool already has a loop that reads input, updates the
world and draws a frame. This guide puts graphs inside that loop: the host runs them
only when your loop asks, on your thread, and two nodes of your own let a graph move
objects of your scene and react to keys. Designers then change behavior in the editor
while the program stays the same.

The code below is
[`examples/game_loop.rs`](@source/app/crates/platform/orange-host/examples/game_loop.rs),
which CI builds and runs. Try it from the repository root:

```sh
cargo run -p orange-host --example game_loop --locked
```

It prints the cube rising half a unit each time the simulated player presses space.

## Own the scene in your program

The scene stays yours. Graphs reach it only through the nodes you give them, so they
cannot touch anything else. Here it is a list of positions and the graphs listening for
keys; in a real engine it would be your entity store or scene graph.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs scene -->

[`Listeners`](@shared/api/orange_sdk/struct.Listeners.html) keeps one firing handle per
graph that uses the trigger, and forgets graphs that have closed.

## Give graphs nodes for it

A [`ServicePackage`](@shared/api/orange_sdk/struct.ServicePackage.html) adds nodes to
the host. Each node has a definition, which is what the editor shows, and a Rust
implementation:

- An action, [`ServiceNode`](@shared/api/orange_sdk/trait.ServiceNode.html), receives
  its data inputs in declared order and returns its outputs. `Move object` adds an
  offset to an object's position and returns the new height.
- A trigger, [`ServiceSource`](@shared/api/orange_sdk/trait.ServiceSource.html), starts
  when a graph opens and fires it through an
  [`Emitter`](@shared/api/orange_sdk/struct.Emitter.html). `On key` fires with the
  key's name.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs nodes -->

A fault from `run` takes the node's **failed** route in the graph, so a bad input never
stops your program. The same package can be built as a [plugin](../custom-nodes/) so
other programs load it too.

## Create the host without threads

[`HostOptions::effect_workers`](@shared/api/orange_host/struct.HostOptions.html) set to
`0` means no background threads: the host does graph work only inside
[`Host::pump`](@shared/api/orange_host/struct.Host.html#method.pump), on the thread that
calls it. Your nodes then run between frames and never race the rest of the program.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs host -->

## Load or build the graph

Usually a designer draws the graph in the editor and you open the saved file, as in
[Run a graph from Rust](../run-a-graph-from-rust/). Your package must be in the
editor's host too, so `Move object` and `On key` appear in **Nodes**: see
[Embed the editor](../egui/).

You can also build a graph in code with the same operations the editor uses. Every
step is checked, and `problems` reports what **Problems** would show:

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs graph -->

## Pump once per frame

Each frame, give the input to your sources, pump, read what changed, and draw:

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs loop -->

`pump` works for a few milliseconds at most, then returns how soon it wants to run
again: `Some(Duration::ZERO)` when work is left, the time until the next timer or
**Wait**, or `None` when no graph needs it. A loop that sleeps between frames can use
it to wake early; a game that draws every frame can ignore it.

## Choose threads or the loop

| | Effect workers (default) | `effect_workers: 0` and `pump` |
| --- | --- | --- |
| Where nodes run | Background threads | Your thread, inside `pump` |
| Slow nodes | Run in parallel | Hold up the frame |
| Shared state | Needs locks | Touched between frames only |
| Fits | Servers, automation, tools | Games, simulations, the browser |

The documentation's live graphs use the loop: in a browser there are no threads, so
each animation frame pumps the host. Keep nodes that wait on the network on a host with
workers, or make them return quickly and report later through a trigger.
