# Automate a garden

This tutorial puts everything together in one automation. Every second the graph reads
a soil sensor's JSON report, keeps the moisture in a variable, and when the soil is
too dry it switches a pump on, waters in three short pulses, counts the watering and
switches the pump off. You use a timer, JSON, a condition, a loop, counters and
variables. It takes about twenty minutes.

You should have done [Make decisions with conditions](../make-decisions/),
[Read values from JSON](../read-json/) and [React to time and events](../time-and-events/),
or be comfortable with what they cover.

## The plan

| Part | Nodes |
| --- | --- |
| A simulated sensor you control with two buttons | **On manual**, **Set variable** |
| Read the sensor every second | **On timer**, **Get variable**, **Parse JSON**, **Read JSON Whole Number** |
| Decide whether to water | **Less**, **Branch** |
| Water in pulses and count | **Increment Counter**, **For Range**, **Wait** |

A real garden would get the report from an [MQTT message](../mqtt/) or an
[HTTP request](../call-an-http-api/) instead of a variable; the rest of the graph stays
the same.

## Declare the variables

| Name | Type | Initial value |
| --- | --- | --- |
| `Sensor reading` | **Text** | `{"sensor": "bed-1", "moisture": 45}` |
| `Moisture` | **Int** | `45` |
| `Pump on` | **Bool** | `false` |
| `Waterings` | **Int** | `0` |
| `Pulses` | **Int** | `0` |

## Simulate the sensor

1. Place [**On manual**](../nodes/core/on-manual/1/) named `Soil dries out`, wired to a
   [**Set variable**](../nodes/core/set-variable/1/) that writes
   `{"sensor": "bed-1", "moisture": 18}` to `Sensor reading`.
2. Place `Rain falls`, which writes `{"sensor": "bed-1", "moisture": 70}`.

<!-- tutorial-graph: garden-sensor plant-watering -->

## Read it every second

1. Place [**On timer**](../nodes/core/on-timer/1/), named `Every second`. Its interval
   is one second by default.
2. Read `Sensor reading` with [**Get variable**](../nodes/core/get-variable/1/), parse
   it with [**Parse JSON**](../nodes/org.orange.json/parse/1/), and read `moisture`
   with [**Read JSON Whole Number**](../nodes/org.orange.json/read-int/1/). Use `100`
   as the fallback, so a broken report reads as wet soil and never starts the pump.
3. Wire the timer to a **Set variable**, `Keep moisture`, that stores the number in
   `Moisture`.

<!-- tutorial-graph: garden-timer plant-watering -->

## Decide

1. Compare the moisture with [**Less**](../nodes/org.orange.math/less/1/) and `30`.
2. Continue from `Keep moisture` to a [**Branch**](../nodes/core/branch/1/), `Too dry?`.
3. On **false**, set `Pump on` to `false` (`Pump stays off`).
4. On **true**, set `Pump on` to `true`.

<!-- tutorial-graph: garden-decision plant-watering -->

## Water in pulses

1. After `Pump on`, add [**Increment Counter**](../nodes/core/increment-counter/1/) for
   `Waterings`.
2. Continue to [**For Range**](../nodes/core/for-range/1/), named `Water in 3 pulses`,
   with [**start**](../nodes/core/for-range/1/#port-start) `0` and
   [**end**](../nodes/core/for-range/1/#port-end) `3`. Its
   [**body**](../nodes/core/for-range/1/#port-body) runs three times.
3. On **body**, increment `Pulses` and then [**Wait**](../nodes/core/wait/1/) 200 ms so
   the water soaks in.
4. On [**completed**](../nodes/core/for-range/1/#port-completed), set `Pump on` to
   `false`.

<!-- tutorial-graph: plant-watering -->

## Run it

1. Press **Run**. Each second `Moisture` is read again; at 45 nothing happens.
2. Fire `Soil dries out`. Within a second `Pump on` turns `true`, `Pulses` climbs by
   three, `Pump on` turns `false`, and `Waterings` goes up. While the soil stays dry,
   it waters again every second.
3. Fire `Rain falls`. `Moisture` reads 70 and watering stops.

## Make it yours

- **Water less often.** Raise the timer's interval in **Properties** to a minute.
- **Connect a real sensor.** Replace the two buttons and the variable with
  [**On MQTT message**](../nodes/org.orange.net/mqtt-message/2/), as in
  [Send and receive MQTT messages](../mqtt/), and publish the pump's state instead of
  only storing it.
- **Run it without the editor.** Load the graph from your own program with
  [Run a graph from Rust](../run-a-graph-from-rust/), or from the terminal with
  `orange run`.

## What you built

A complete automation: a schedule starts the work, JSON brings data in, a condition
picks what to do, a loop repeats an action, and variables keep the state you can see
and test. Every larger graph is these same pieces, combined.
