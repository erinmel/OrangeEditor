# Send and receive MQTT messages

MQTT is how many sensors, lights and home automation systems talk. This guide builds a
garden controller: a sensor publishes JSON readings to `garden/bed-1/moisture`, the
graph stores the moisture, and it publishes `on` or `off` to `garden/bed-1/pump`.
It assumes you know [conditions](../make-decisions/) and [reading JSON](../read-json/).

MQTT needs a broker and the network, so this graph runs in the desktop editor or with
`orange run`, not in this page.

## Start a broker to test with

Any MQTT 3.1.1 broker works. For a local test, install
[Mosquitto](https://mosquitto.org/download/) and run it in a terminal:

```sh
mosquitto -v
```

It listens on `mqtt://127.0.0.1:1883` without a password.

## Declare the connection

1. Open **Connections** and add one with the adapter **MQTT**. Name it `Local broker`.
2. Set the URL to `mqtt://127.0.0.1:1883` and add `garden/bed-1/moisture` to its
   topics. The connection subscribes to these topics and keeps the session open while
   the graph runs, reconnecting on its own.

For a broker with a login, put the user name in the settings and keep the password in
the system's credential store: the setting then holds a `credential://` reference, never
the password itself. Use `mqtts://` for TLS.

## React to each message

1. Place [**On MQTT message**](../nodes/org.orange.net/mqtt-message/2/), choose
   `Local broker` and set its
   [**topic**](../nodes/org.orange.net/mqtt-message/2/#port-topic) filter to
   `garden/bed-1/moisture`. It fires once per text message. Its
   [**payload**](../nodes/org.orange.net/mqtt-message/2/#port-payload) is a list:
   the topic, then the text.
2. Take the text with [**List get**](../nodes/org.orange.collections/list-get/1/) at
   index `1`, and turn the optional result into text with
   [**Value or Fallback**](../nodes/core/coalesce/1/), falling back to `{}`.
3. Parse it with [**Parse JSON**](../nodes/org.orange.json/parse/1/) and read
   `moisture` with [**Read JSON Whole Number**](../nodes/org.orange.json/read-int/1/),
   fallback `100`. Store it in an **Int** variable `Moisture` from the message trigger.

## Publish the decision

1. Continue to a [**Branch**](../nodes/core/branch/1/) whose condition is
   [**Less**](../nodes/org.orange.math/less/1/) than `30`.
2. On **true**, place [**Publish MQTT message**](../nodes/org.orange.net/mqtt-publish/1/)
   on `Local broker` with topic `garden/bed-1/pump` and text `on`. On **false**, the
   same with `off`. Publishing waits for the broker to accept the message.

<!-- tutorial-graph: mqtt-garden -->

## Try it

Run the graph in the editor. In a second terminal, watch the pump topic:

```sh
mosquitto_sub -t garden/bed-1/pump -v
```

In a third, play the sensor:

```sh
mosquitto_pub -t garden/bed-1/moisture -m '{"moisture": 12}'
mosquitto_pub -t garden/bed-1/moisture -m '{"moisture": 60}'
```

The second terminal prints `garden/bed-1/pump on`, then `garden/bed-1/pump off`, and
`Moisture` follows in **Variables**.

## Going further

- Subscribe to several sensors with a wildcard such as `garden/+/moisture`, and read
  which one spoke from the topic, the payload's first item.
- Retain the pump's state (the **retain** input) so a device that connects later gets
  the last value at once.
- Combine with a timer and a loop as in [Automate a garden](../automate-a-garden/).
- The same connection pattern works for WebSocket and AMQP; see the
  [network nodes](../nodes/#category-network).
