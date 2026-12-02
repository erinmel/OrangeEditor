# React to time and events

Automations often depend on time: do something every second, or notice that something
has *stopped* happening. In this tutorial you build a watchdog. A heartbeat button
announces an event, a listener restarts a countdown each time it hears it, and a
variable turns `true` when 750 ms pass without a heartbeat. You meet
[**Dispatch**](../nodes/core/emit/1/), [**Listen**](../nodes/core/on-event/1/),
[**Wait**](../nodes/core/wait/1/) and [**On timer**](../nodes/core/on-timer/1/). It
takes about ten minutes.

You should know how to declare variables and fire a trigger. If you do not, start with
[Count button presses](../count-button-presses/).

## Declare the variable

In **Variables**, add `Idle` with the type **Bool** and the initial value `false`.

## Send and hear an event

An event is a named message that any part of the graph can send and any part can
listen to.

1. Place [**On manual**](../nodes/core/on-manual/1/) named `Heartbeat` and wire it to
   [**Dispatch**](../nodes/core/emit/1/), named `Send heartbeat`.
2. In **Properties**, choose **New event**, name it `Heartbeat`, pick the payload type
   **Bool** and select **Create and assign**. Set the payload to `true`.
3. Place [**Listen**](../nodes/core/on-event/1/), named `Restart countdown`, and choose
   the same event. It is a trigger: each heartbeat starts an activation here.
4. Wire it to a [**Set variable**](../nodes/core/set-variable/1/), `Clear idle`, that
   sets `Idle` to `false`.

<!-- tutorial-graph: watchdog-event idle-watchdog -->

The sender does not know who listens. You can add more listeners later, or move the
sender to [another graph](../share-between-graphs/), without changing this one.

## Count down, and start again on each heartbeat

1. After `Clear idle`, place [**Wait**](../nodes/core/wait/1/) and set its duration to
   `750 ms`. The activation pauses there without holding up anything else.
2. After **Wait**, place a **Set variable**, `Mark idle`, that sets `Idle` to `true`.
3. `Restart countdown` must start over when a heartbeat arrives mid-countdown. That
   is its *activation mode*: **replace** cancels the activation in progress and starts
   a fresh one, where the default, **queue**, would wait for it to finish. The editor
   does not show this setting yet, so start from the
   [example graph](../examples/#idle-watchdog), whose listener already uses it, or set
   `"mode": "replace"` in the node's `activation` in the saved file.

<!-- tutorial-graph: idle-watchdog -->

## Run it

Press **Run** and fire `Heartbeat` a few times quickly: `Idle` stays `false`. Stop
pressing, and three quarters of a second later it turns `true`. Fire again and it goes
back to `false`.

## Do something on a schedule

[**On timer**](../nodes/core/on-timer/1/) is a trigger that fires on its own, every
interval you set in **Properties** (one second by default). Its
[**missed**](../nodes/core/on-timer/1/#port-missed) output says how many ticks were
skipped because the graph was busy, so slow work never piles up.
[Automate a garden](../automate-a-garden/) uses one to check a sensor every second.

## What you built

- **Events decouple senders from listeners.** **Dispatch** names what happened;
  each **Listen** decides what to do about it.
- **Waiting is a step.** **Wait** pauses one activation, not the graph.
- **Activation modes decide overlaps.** **replace** restarts work in progress; the
  default, **queue**, lines new activations up behind the running one.

Next, combine time, JSON, conditions and a loop in
[Automate a garden](../automate-a-garden/).
