# Reacciona al tiempo y a los eventos

Las automatizaciones suelen depender del tiempo: hacer algo cada segundo o notar que algo
ha *dejado* de ocurrir. En este tutorial construyes un vigilante. Un botón de latido
anuncia un evento, un oyente reinicia una cuenta atrás cada vez que lo oye y una
variable pasa a `true` cuando pasan 750 ms sin latidos. Conoces
[**Despachar**](../nodes/core/emit/1/), [**Escuchar**](../nodes/core/on-event/1/),
[**Esperar**](../nodes/core/wait/1/) y [**Con temporizador**](../nodes/core/on-timer/1/).
Lleva unos diez minutos.

Debes saber declarar variables y disparar un disparador. Si no, empieza por
[Cuenta las pulsaciones de un botón](../count-button-presses/).

<h2 id="declare-the-variable">Declara la variable</h2>

En **Variables**, añade `Idle` con el tipo **Booleano** y el valor inicial `false`.

<h2 id="send-and-hear-an-event">Envía y escucha un evento</h2>

Un evento es un mensaje con nombre que cualquier parte del grafo puede enviar y
cualquier parte puede escuchar.

1. Coloca [**Manual**](../nodes/core/on-manual/1/) llamado `Heartbeat` y conéctalo con
   [**Despachar**](../nodes/core/emit/1/), llamado `Send heartbeat`.
2. En **Propiedades**, elige **Nuevo evento**, llámalo `Heartbeat`, elige el tipo de
   carga **Booleano** y pulsa **Crear y asignar**. Pon la carga en `true`.
3. Coloca [**Escuchar**](../nodes/core/on-event/1/), llamado `Restart countdown`, y elige
   el mismo evento. Es un disparador: cada latido inicia aquí una activación.
4. Conéctalo con un [**Escribir variable**](../nodes/core/set-variable/1/),
   `Clear idle`, que pone `Idle` en `false`.

<!-- tutorial-graph: watchdog-event idle-watchdog -->

Quien envía no sabe quién escucha. Puedes añadir más oyentes después, o llevar el envío
a [otro grafo](../share-between-graphs/), sin cambiar este.

<h2 id="count-down-and-start-again-on-each-heartbeat">Cuenta atrás y empieza de nuevo con cada latido</h2>

1. Después de `Clear idle`, coloca [**Esperar**](../nodes/core/wait/1/) y pon su
   duración en `750 ms`. La activación se detiene ahí sin frenar nada más.
2. Después de **Esperar**, coloca un **Escribir variable**, `Mark idle`, que pone `Idle`
   en `true`.
3. `Restart countdown` debe empezar de nuevo cuando llega un latido a mitad de la cuenta
   atrás. Eso es su *modo de activación*: **replace** cancela la activación en curso e
   inicia otra, mientras que el modo predeterminado, **queue**, esperaría a que
   terminara. El editor aún no muestra este ajuste, así que parte del
   [grafo de ejemplo](../examples/#idle-watchdog), cuyo oyente ya lo usa, o pon
   `"mode": "replace"` en la `activation` del nodo en el archivo guardado.

<!-- tutorial-graph: idle-watchdog -->

<h2 id="run-it">Ejecútalo</h2>

Pulsa **Ejecutar** y dispara `Heartbeat` varias veces seguidas: `Idle` sigue en `false`.
Deja de pulsar y, tres cuartos de segundo después, pasa a `true`. Dispara otra vez y
vuelve a `false`.

<h2 id="do-something-on-a-schedule">Haz algo según un horario</h2>

[**Con temporizador**](../nodes/core/on-timer/1/) es un disparador que se activa solo,
cada intervalo que fijes en **Propiedades** (un segundo por defecto). Su salida
[**missed**](../nodes/core/on-timer/1/#port-missed) indica cuántos ciclos se saltaron
porque el grafo estaba ocupado, así que el trabajo lento nunca se acumula.
[Automatiza un jardín](../automate-a-garden/) usa uno para revisar un sensor cada
segundo.

<h2 id="what-you-built">Qué construiste</h2>

- **Los eventos separan a quien envía de quien escucha.** **Despachar** nombra lo que
  ocurrió y cada **Escuchar** decide qué hacer.
- **Esperar es un paso.** **Esperar** detiene una activación, no el grafo.
- **Los modos de activación deciden qué pasa al solaparse.** **replace** reinicia el
  trabajo en curso; el predeterminado, **queue**, pone las nuevas activaciones en cola
  tras la que se está ejecutando.

Después, combina tiempo, JSON, condiciones y un bucle en
[Automatiza un jardín](../automate-a-garden/).
