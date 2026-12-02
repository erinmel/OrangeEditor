# Make decisions with conditions

In this tutorial you build a thermostat: two buttons change a temperature, and the
graph turns heating on when it is too cold and off again when it is warm enough. You
meet [**Branch**](../nodes/core/branch/1/), which picks one of two execution routes,
and a comparison that feeds it a yes-or-no answer. It takes about ten minutes.

You should know how to place nodes, wire them and fire a trigger. If you do not, start
with [Count button presses](../count-button-presses/).

## Declare the variables

1. Open the editor with an empty graph:

   ```sh
   cargo run -p orange-desktop --locked
   ```

2. In **Variables**, add `Temperature` with the type **Int** and the initial value `20`.
3. Add `Heating` with the type **Bool** and the initial value `false`.

## Add the two buttons

1. Place [**On manual**](../nodes/core/on-manual/1/) and name it `Warmer`. Wire it to
   [**Increment Counter**](../nodes/core/increment-counter/1/), named `Add a degree`,
   with `Temperature` as its variable.
2. Do the same for `Colder` with [**Decrement Counter**](../nodes/core/decrement-counter/1/),
   named `Take a degree`.

Select **Run** under the graph, then **Fire** on `Warmer` and `Colder`, and watch
`Temperature` change in **Variables**:

<!-- tutorial-graph: thermostat-buttons thermostat-with-branch -->

## Ask a question

A condition is a data value of type **Bool**: `true` or `false`. Comparison nodes make
one from two numbers.

1. Place [**Get variable**](../nodes/core/get-variable/1/) and choose `Temperature`.
2. Place [**Less**](../nodes/org.orange.math/less/1/), name it `Below 19?`, wire
   **Get variable**'s [**value**](../nodes/core/get-variable/1/#port-value) to its
   [**a**](../nodes/org.orange.math/less/1/#port-a), and set
   [**b**](../nodes/org.orange.math/less/1/#port-b) to `19` in **Properties**.
3. Place [**Branch**](../nodes/core/branch/1/) and name it `Too cold?`. Wire **Less**'s
   [**result**](../nodes/org.orange.math/less/1/#port-result) to its
   [**condition**](../nodes/core/branch/1/#port-condition).
4. Wire the **Exit** of both `Add a degree` and `Take a degree` to **Branch**'s
   **Enter**. An input can take several execution wires: whichever button ran
   continues here.

<!-- tutorial-graph: thermostat-condition thermostat-with-branch -->

## Act on the answer

**Branch** has two execution outputs. [**true**](../nodes/core/branch/1/#port-true)
runs when the condition is `true`, [**false**](../nodes/core/branch/1/#port-false)
when it is not. Exactly one of them runs each time.

1. Place [**Set variable**](../nodes/core/set-variable/1/), name it `Heating on`,
   choose `Heating` and set the value to `true`. Wire **Branch**'s **true** to it.
2. Place another, `Heating off`, with `Heating` and `false`. Wire **false** to it.

<!-- tutorial-graph: thermostat-with-branch -->

## Run it

1. Check that **Problems** is empty, then press **Run**.
2. Fire `Colder` twice. `Temperature` goes to 18 and `Heating` turns `true`.
3. Fire `Warmer` once. At 19 the answer to *below 19?* is no, and `Heating` turns
   `false` again.

You can try this in the graph above without installing anything.

## What you built

- **A condition is data, a decision is execution.** **Less** computes `true` or
  `false` when **Branch** asks for it; **Branch** then follows one route.
- **Comparisons read the latest value.** **Get variable** runs after the counter has
  changed, so the branch sees the new temperature.
- **Several routes can join.** Both buttons share one decision instead of two copies.

For more than two outcomes, use [**Switch**](../nodes/core/switch/1/), which picks a
route by value. Several conditions combine with
[**And**](../nodes/core/all-conditions/1/) and
[**Or**](../nodes/core/any-conditions/1/). Next,
[repeat an action with a loop](../repeat-with-a-loop/).
