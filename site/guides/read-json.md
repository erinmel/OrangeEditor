# Read values from JSON

Most services answer in JSON. In this tutorial you take a weather report as JSON text,
read the city and a nested temperature from it, keep them in variables, and give
advice that depends on the temperature. You meet
[**Parse JSON**](../nodes/org.orange.json/parse/1/) and the nodes that read one field
with a fallback. It takes about fifteen minutes.

You should know how to declare variables and use [**Branch**](../nodes/core/branch/1/).
If you do not, start with [Make decisions with conditions](../make-decisions/).

## The report

The graph reads this text. In a real automation it would come from an
[HTTP request](../call-an-http-api/) or an [MQTT message](../mqtt/); here it is the
initial value of a variable, so you can change it and try again.

```json
{"city": "Lima", "temperature": {"now": 31.5, "unit": "C"}, "alerts": ["sun"]}
```

## Declare the variables

In **Variables**, add:

| Name | Type | Initial value |
| --- | --- | --- |
| `Report` | **Text** | the JSON above |
| `City` | **Text** | none |
| `Temperature` | **Float** | none |
| `Advice` | **Text** | none |

## Parse the text once

1. Place [**Get variable**](../nodes/core/get-variable/1/) and choose `Report`.
2. Place [**Parse JSON**](../nodes/org.orange.json/parse/1/) and wire **value** to its
   [**text**](../nodes/org.orange.json/parse/1/#port-text). Its
   [**result**](../nodes/org.orange.json/parse/1/#port-result) is a JSON value that
   any number of readers can share.

## Read the city

1. Place [**Read JSON Text**](../nodes/org.orange.json/read-text/1/), name it
   `City name`, and wire **Parse JSON**'s **result** to its
   [**value**](../nodes/org.orange.json/read-text/1/#port-value).
2. In **Properties**, set [**path**](../nodes/org.orange.json/read-text/1/#port-path)
   to `city` and [**fallback**](../nodes/org.orange.json/read-text/1/#port-fallback)
   to `somewhere`. The fallback is used when the field is missing or is not text, so
   a bad report never stops the graph.
3. Place [**On manual**](../nodes/core/on-manual/1/) named `Read the report`, and wire
   it to a [**Set variable**](../nodes/core/set-variable/1/) for `City` whose
   **value** comes from `City name`.

Select a reader to see its path and fallback in **Properties**:

<!-- tutorial-graph: weather-parse weather-from-json -->

## Read a nested number

A path walks into the document: `temperature.now` is the `now` field inside
`temperature`. Lists take an index, such as `alerts[0]`.

1. Place [**Read JSON Number**](../nodes/org.orange.json/read-number/1/), name it
   `Temperature now`, wire **Parse JSON**'s **result** to it, and set the path to
   `temperature.now` and the fallback to `0`.
2. Continue the execution wire to a **Set variable** for `Temperature` that takes this
   number.

For whole numbers use [**Read JSON Whole Number**](../nodes/org.orange.json/read-int/1/),
and for `true` or `false` use [**Read JSON Bool**](../nodes/org.orange.json/read-bool/1/).

## Decide on the value

1. Place [**Greater or equal**](../nodes/org.orange.math/greater-or-equal/1/), wire the
   temperature to **a** and set **b** to `30`.
2. Continue to a [**Branch**](../nodes/core/branch/1/) named `Is it hot?` whose
   condition is that comparison.
3. On **true**, set `Advice` to `Hot: stay in the shade`; on **false**, to
   `Mild: good for a walk`.

<!-- tutorial-graph: weather-from-json -->

## Run it

Press **Run** and fire `Read the report`. **Variables** shows `City = Lima`,
`Temperature = 31.5` and the hot advice. Stop the graph, change `Report`'s
`31.5` to `22`, run it again and fire: the advice changes. Remove the `city` field and
`City` becomes `somewhere`.

## What you built

- **Parse once, read many times.** One **Parse JSON** feeds every reader.
- **Every read has a fallback.** Missing or mistyped fields give the fallback instead
  of a fault, so you decide what a bad message means.
- **JSON becomes typed values.** After a reader, the value is an ordinary **Text** or
  **Float** that comparisons and variables understand.

Next, [react to time and events](../time-and-events/), or put JSON, conditions and a
loop together in [Automate a garden](../automate-a-garden/).
