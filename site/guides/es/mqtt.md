# Envía y recibe mensajes MQTT

MQTT es como se comunican muchos sensores, luces y sistemas domóticos. Esta guía
construye un controlador de jardín: un sensor publica lecturas JSON en
`garden/bed-1/moisture`, el grafo guarda la humedad y publica `on` u `off` en
`garden/bed-1/pump`. Supone que conoces las [condiciones](../make-decisions/) y
[la lectura de JSON](../read-json/).

MQTT necesita un broker y la red, así que este grafo se ejecuta en el editor de
escritorio o con `orange run`, no en esta página.

<h2 id="start-a-broker-to-test-with">Inicia un broker para probar</h2>

Sirve cualquier broker MQTT 3.1.1. Para una prueba local, instala
[Mosquitto](https://mosquitto.org/download/) y ejecútalo en una terminal:

```sh
mosquitto -v
```

Escucha en `mqtt://127.0.0.1:1883` sin contraseña.

<h2 id="declare-the-connection">Declara la conexión</h2>

1. Abre **Conexiones** y añade una con el adaptador **MQTT**. Llámala `Local broker`.
2. Pon la URL `mqtt://127.0.0.1:1883` y añade `garden/bed-1/moisture` a sus temas. La
   conexión se suscribe a estos temas y mantiene la sesión abierta mientras el grafo se
   ejecuta, y se reconecta sola.

Para un broker con usuario, pon el nombre de usuario en los ajustes y guarda la
contraseña en el almacén de credenciales del sistema: el ajuste guarda entonces una
referencia `credential://`, nunca la contraseña. Usa `mqtts://` para TLS.

<h2 id="react-to-each-message">Reacciona a cada mensaje</h2>

1. Coloca [**Al mensaje MQTT**](../nodes/org.orange.net/mqtt-message/2/), elige
   `Local broker` y pon su filtro de
   [**topic**](../nodes/org.orange.net/mqtt-message/2/#port-topic) en
   `garden/bed-1/moisture`. Se dispara una vez por cada mensaje de texto. Su
   [**payload**](../nodes/org.orange.net/mqtt-message/2/#port-payload) es una lista: el
   tema y después el texto.
2. Toma el texto con [**Elemento de la lista**](../nodes/org.orange.collections/list-get/1/)
   en el índice `1` y convierte el resultado opcional en texto con
   [**Valor o alternativa**](../nodes/core/coalesce/1/), con `{}` como alternativa.
3. Interprétalo con [**Leer JSON**](../nodes/org.orange.json/parse/1/) y lee `moisture`
   con [**Leer entero JSON**](../nodes/org.orange.json/read-int/1/), con alternativa
   `100`. Guárdalo en una variable **Entero** `Moisture` desde el disparador del mensaje.

<h2 id="publish-the-decision">Publica la decisión</h2>

1. Continúa hasta una [**Rama**](../nodes/core/branch/1/) cuya condición sea
   [**Menor**](../nodes/org.orange.math/less/1/) que `30`.
2. En **verdadero**, coloca
   [**Publicar mensaje MQTT**](../nodes/org.orange.net/mqtt-publish/1/) en
   `Local broker` con el tema `garden/bed-1/pump` y el texto `on`. En **falso**, lo
   mismo con `off`. Publicar espera a que el broker acepte el mensaje.

<!-- tutorial-graph: mqtt-garden -->

<h2 id="try-it">Pruébalo</h2>

Ejecuta el grafo en el editor. En una segunda terminal, observa el tema de la bomba:

```sh
mosquitto_sub -t garden/bed-1/pump -v
```

En una tercera, haz de sensor:

```sh
mosquitto_pub -t garden/bed-1/moisture -m '{"moisture": 12}'
mosquitto_pub -t garden/bed-1/moisture -m '{"moisture": 60}'
```

La segunda terminal muestra `garden/bed-1/pump on` y después `garden/bed-1/pump off`, y
`Moisture` cambia en **Variables**.

<h2 id="going-further">Ir más allá</h2>

- Suscríbete a varios sensores con un comodín como `garden/+/moisture` y averigua cuál
  habló por el tema, el primer elemento de la carga.
- Retén el estado de la bomba (la entrada **retain**) para que un dispositivo que se
  conecte después reciba el último valor al instante.
- Combínalo con un temporizador y un bucle como en
  [Automatiza un jardín](../automate-a-garden/).
- El mismo patrón de conexión funciona con WebSocket y AMQP; consulta los
  [nodos de red](../nodes/#category-network).
